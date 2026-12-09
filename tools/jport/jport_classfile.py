"""Minimal JVM class-file parser for jport.

Clean-room: parses only the constant pool, class/field/method headers and
annotation attributes. Code attributes (bytecode) are skipped by length.
"""
import struct

ACC_PUBLIC = 0x0001
ACC_PRIVATE = 0x0002
ACC_PROTECTED = 0x0004
ACC_STATIC = 0x0008
ACC_FINAL = 0x0010
ACC_INTERFACE = 0x0200
ACC_ABSTRACT = 0x0400

# tag -> (name)
CP_UTF8, CP_INT, CP_FLOAT, CP_LONG, CP_DOUBLE = 1, 3, 4, 5, 6
CP_CLASS, CP_STRING, CP_FIELDREF, CP_METHODREF, CP_IMETHODREF = 7, 8, 9, 10, 11
CP_NAMEANDTYPE, CP_METHODHANDLE, CP_METHODTYPE, CP_DYNAMIC = 12, 15, 16, 17
CP_INDYNAMIC, CP_MODULE, CP_PACKAGE = 18, 19, 20


class ClassFormatError(Exception):
    pass


class _Reader:
    __slots__ = ("b", "p")

    def __init__(self, b, p=0):
        self.b = b
        self.p = p

    def u1(self):
        v = self.b[self.p]
        self.p += 1
        return v

    def u2(self):
        v = struct.unpack_from(">H", self.b, self.p)[0]
        self.p += 2
        return v

    def u4(self):
        v = struct.unpack_from(">I", self.b, self.p)[0]
        self.p += 4
        return v

    def skip(self, n):
        self.p += n
        if self.p > len(self.b):
            raise ClassFormatError("truncated")


def decode_mutf8(raw):
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        pass
    # modified UTF-8: 0xC0 0x80 = NUL, surrogate pairs as 3-byte each
    out = []
    i, n = 0, len(raw)
    while i < n:
        c = raw[i]
        if c < 0x80:
            out.append(c)
            i += 1
        elif (c & 0xE0) == 0xC0 and i + 1 < n:
            out.append(((c & 0x1F) << 6) | (raw[i + 1] & 0x3F))
            i += 2
        elif (c & 0xF0) == 0xE0 and i + 2 < n:
            out.append(((c & 0x0F) << 12) | ((raw[i + 1] & 0x3F) << 6) | (raw[i + 2] & 0x3F))
            i += 3
        else:
            out.append(0xFFFD)
            i += 1
    s = "".join(chr(c) for c in out)
    return s.encode("utf-16", "surrogatepass").decode("utf-16", "replace")


class ClassFile:
    def __init__(self):
        self.minor = self.major = 0
        self.cp = [None]          # index -> tuple (tag, ...)
        self.access = 0
        self.name = ""            # internal name a/b/C
        self.super_name = None
        self.interfaces = []
        self.fields = []          # dicts: name, desc, access, annotations
        self.methods = []
        self.annotations = []     # class-level (visible + invisible)
        self.source_file = None
        self.cp_end = 0           # file offset just after the constant pool

    # --- constant pool helpers
    def utf8(self, i):
        e = self.cp[i]
        return e[1] if e and e[0] == CP_UTF8 else ""

    def class_name(self, i):
        if not i:
            return None
        e = self.cp[i]
        return self.utf8(e[1]) if e and e[0] == CP_CLASS else None

    def name_and_type(self, i):
        e = self.cp[i]
        return self.utf8(e[1]), self.utf8(e[2])

    def member_refs(self):
        """Yield (kind, owner, name, desc) for Fieldref/Methodref/InterfaceMethodref."""
        for e in self.cp:
            if e and e[0] in (CP_FIELDREF, CP_METHODREF, CP_IMETHODREF):
                owner = self.class_name(e[1])
                n, d = self.name_and_type(e[2])
                kind = {CP_FIELDREF: "field", CP_METHODREF: "method", CP_IMETHODREF: "imethod"}[e[0]]
                yield kind, owner, n, d

    def class_refs(self):
        """All CONSTANT_Class names (internal form; may be array descriptors)."""
        for e in self.cp:
            if e and e[0] == CP_CLASS:
                yield self.utf8(e[1])

    def strings(self):
        for e in self.cp:
            if e and e[0] == CP_STRING:
                yield self.utf8(e[1])

    def utf8_entries(self):
        for e in self.cp:
            if e and e[0] == CP_UTF8:
                yield e[1]


def _read_element_value(r, cf):
    tag = chr(r.u1())
    if tag in "BCDFIJSZs":
        idx = r.u2()
        e = cf.cp[idx]
        if tag == "s":
            return ("s", cf.utf8(idx))
        if e is None:
            return (tag, None)
        return (tag, e[1] if e[0] != CP_UTF8 else e[1])
    if tag == "e":
        t = cf.utf8(r.u2())
        c = cf.utf8(r.u2())
        return ("e", (t, c))
    if tag == "c":
        return ("c", cf.utf8(r.u2()))
    if tag == "@":
        return ("@", _read_annotation(r, cf))
    if tag == "[":
        n = r.u2()
        return ("[", [_read_element_value(r, cf) for _ in range(n)])
    raise ClassFormatError("bad element_value tag %r" % tag)


def _read_annotation(r, cf):
    type_desc = cf.utf8(r.u2())
    n = r.u2()
    elems = {}
    for _ in range(n):
        name = cf.utf8(r.u2())
        elems[name] = _read_element_value(r, cf)
    return Annotation(type_desc, elems)


class Annotation:
    """type is a descriptor like Lorg/spongepowered/asm/mixin/Mixin;"""
    __slots__ = ("type", "elements")

    def __init__(self, type_desc, elements):
        self.type = type_desc
        self.elements = elements

    @property
    def name(self):
        """Dotted fqcn of the annotation type."""
        t = self.type
        if t.startswith("L") and t.endswith(";"):
            t = t[1:-1]
        return t.replace("/", ".")

    def value(self, key="value", default=None):
        """Plain python value of an element: scalars, str for class/enum,
        list for arrays, Annotation for nested."""
        ev = self.elements.get(key)
        return plain(ev) if ev is not None else default

    def has(self, key):
        return key in self.elements


def plain(ev):
    tag, v = ev
    if tag == "[":
        return [plain(x) for x in v]
    if tag == "e":
        return v[1]
    if tag == "c":
        return v  # return descriptor, e.g. Lnet/minecraft/Foo;
    if tag == "@":
        return v
    return v


def descriptor_to_class(desc):
    """'Lfoo/Bar;' -> 'foo.Bar'; leaves primitives/arrays alone-ish."""
    if desc.startswith("L") and desc.endswith(";"):
        return desc[1:-1].replace("/", ".")
    return desc.replace("/", ".")


def _read_annotations_attr(r, cf):
    n = r.u2()
    return [_read_annotation(r, cf) for _ in range(n)]


_ANN_ATTRS = ("RuntimeVisibleAnnotations", "RuntimeInvisibleAnnotations")


def _read_attrs(r, cf, want_ann=True):
    """Read attribute table; return (annotations, extras dict)."""
    anns = []
    extras = {}
    n = r.u2()
    for _ in range(n):
        name = cf.utf8(r.u2())
        length = r.u4()
        end = r.p + length
        if name in _ANN_ATTRS and want_ann:
            anns.extend(_read_annotations_attr(_Reader(r.b, r.p), cf))
        elif name == "SourceFile" and length == 2:
            extras["SourceFile"] = cf.utf8(struct.unpack_from(">H", r.b, r.p)[0])
        r.p = end  # skips Code etc. wholesale
        if r.p > len(r.b):
            raise ClassFormatError("attribute overruns file")
    return anns, extras


def parse_class(data):
    if len(data) < 10 or data[:4] != b"\xca\xfe\xba\xbe":
        raise ClassFormatError("bad magic")
    r = _Reader(data, 4)
    cf = ClassFile()
    cf.minor = r.u2()
    cf.major = r.u2()
    count = r.u2()
    cf.cp = [None] * count
    i = 1
    while i < count:
        tag = r.u1()
        if tag == CP_UTF8:
            ln = r.u2()
            raw = bytes(data[r.p:r.p + ln])
            r.skip(ln)
            cf.cp[i] = (tag, decode_mutf8(raw))
        elif tag == CP_INT:
            cf.cp[i] = (tag, struct.unpack_from(">i", data, r.p)[0]); r.skip(4)
        elif tag == CP_FLOAT:
            cf.cp[i] = (tag, struct.unpack_from(">f", data, r.p)[0]); r.skip(4)
        elif tag == CP_LONG:
            cf.cp[i] = (tag, struct.unpack_from(">q", data, r.p)[0]); r.skip(8); i += 1
        elif tag == CP_DOUBLE:
            cf.cp[i] = (tag, struct.unpack_from(">d", data, r.p)[0]); r.skip(8); i += 1
        elif tag in (CP_CLASS, CP_STRING, CP_METHODTYPE, CP_MODULE, CP_PACKAGE):
            cf.cp[i] = (tag, r.u2())
        elif tag in (CP_FIELDREF, CP_METHODREF, CP_IMETHODREF, CP_NAMEANDTYPE,
                     CP_DYNAMIC, CP_INDYNAMIC):
            a = r.u2(); b = r.u2()
            cf.cp[i] = (tag, a, b)
        elif tag == CP_METHODHANDLE:
            kind = r.u1(); ref = r.u2()
            cf.cp[i] = (tag, kind, ref)
        else:
            raise ClassFormatError("unknown constant pool tag %d at %d" % (tag, i))
        i += 1
    cf.cp_end = r.p
    cf.access = r.u2()
    cf.name = cf.class_name(r.u2())
    cf.super_name = cf.class_name(r.u2())
    cf.interfaces = [cf.class_name(r.u2()) for _ in range(r.u2())]
    for target in (cf.fields, cf.methods):
        for _ in range(r.u2()):
            acc = r.u2()
            nm = cf.utf8(r.u2())
            desc = cf.utf8(r.u2())
            anns, _x = _read_attrs(r, cf)
            target.append({"name": nm, "desc": desc, "access": acc, "annotations": anns})
    cf.annotations, extras = _read_attrs(r, cf)
    cf.source_file = extras.get("SourceFile")
    return cf
