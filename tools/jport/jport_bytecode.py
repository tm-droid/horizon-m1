"""Full class-file reader for jport's Java->Rust translation (Code, exceptions, bootstrap methods).

Builds on jport_classfile (constant pool + headers). Python stdlib only.

Instruction form: (pc, opcode_name, operands) with operands a tuple:
  branches                    (target_pc,)            absolute pc
  bipush/sipush               (value,)
  ldc/ldc_w/ldc2_w            (Const,)                Const(kind, value), kind in
                              int float long double String Class MethodType MethodHandle Dynamic
  get/putstatic/field         (owner, name, desc)
  invokevirtual/special/static/interface   (owner, name, desc)   (invokeinterface count dropped)
  invokedynamic               (bsm_index, name, desc)             index into ClassInfo.bootstrap_methods
  new/anewarray/checkcast/instanceof       (class_name,)
  newarray                    (elem_type_name,)       e.g. "int"
  multianewarray              (class_name, dims)
  load/store/ret              (local_index,) ; iinc (local_index, delta) ; xload_0 etc. have ()
  tableswitch                 (default_pc, low, high, [target_pc, ...])
  lookupswitch                (default_pc, [(match, target_pc), ...])
`wide` is folded into the instruction it widens (same name, pc of the wide byte).
"""
from __future__ import annotations

import struct
import zipfile
from typing import NamedTuple

import jport_classfile as cf_mod
from jport_classfile import (CP_CLASS, CP_DOUBLE, CP_DYNAMIC, CP_FIELDREF, CP_FLOAT, CP_IMETHODREF,
                             CP_INDYNAMIC, CP_INT, CP_LONG, CP_METHODHANDLE, CP_METHODREF,
                             CP_METHODTYPE, CP_STRING, CP_UTF8)


class BytecodeError(Exception):
    pass


class Const(NamedTuple):
    kind: str
    value: object


class MethodHandle(NamedTuple):
    kind: int          # JVMS 5.4.3.5 reference_kind, 1..9
    owner: str
    name: str
    desc: str


class ExceptionEntry(NamedTuple):
    start: int
    end: int
    handler: int
    catch: str | None


class BootstrapMethod(NamedTuple):
    handle: MethodHandle
    args: list


class CodeInfo:
    def __init__(self, max_stack, max_locals, code_length, instructions, exceptions, lines):
        self.max_stack = max_stack
        self.max_locals = max_locals
        self.code_length = code_length
        self.instructions = instructions   # [(pc, name, operands)]
        self.exceptions = exceptions       # [ExceptionEntry]
        self.lines = lines                 # [(start_pc, line)] (may be empty)


class MethodInfo:
    def __init__(self, name, desc, access, code):
        self.name, self.desc, self.access, self.code = name, desc, access, code


class FieldInfo:
    def __init__(self, name, desc, access, constant_value):
        self.name, self.desc, self.access, self.constant_value = name, desc, access, constant_value


class ClassInfo:
    def __init__(self):
        self.name = ""
        self.super_name = None
        self.interfaces = []
        self.access = 0
        self.major = 0
        self.fields = []
        self.methods = []
        self.bootstrap_methods = []
        self.inner_classes = []   # [(inner, outer|None, simple_name|None, access)]
        self.jar = ""             # "" = outer jar; else the nested jar's path, e.g. META-INF/jars/x.jar

    def member_refs(self):
        """Set of (kind, owner, name, desc): kind in getstatic putstatic getfield putfield
        invokevirtual invokespecial invokestatic invokeinterface handle:<n>; from code, ldc
        MethodHandles and bootstrap arguments."""
        out = set()

        def handle(h):
            out.add(("handle:%d" % h.kind, h.owner, h.name, h.desc))

        for m in self.methods:
            if not m.code:
                continue
            for _pc, op, ops in m.code.instructions:
                if op in _MEMBER_OPS:
                    out.add((op,) + tuple(ops))
                elif op in ("ldc", "ldc_w") and ops[0].kind == "MethodHandle":
                    handle(ops[0].value)
        for bm in self.bootstrap_methods:
            handle(bm.handle)
            for a in bm.args:
                if isinstance(a, Const) and a.kind == "MethodHandle":
                    handle(a.value)
        return out


# ---------------------------------------------------------------- descriptors

_PRIM_SLOTS = {"B": 1, "C": 1, "F": 1, "I": 1, "S": 1, "Z": 1, "J": 2, "D": 2, "V": 0}


def _one_type(desc, i):
    j = i
    while desc[j] == "[":
        j += 1
    if desc[j] == "L":
        j = desc.index(";", j)
    elif desc[j] not in _PRIM_SLOTS:
        raise ValueError("bad type char %r in %r" % (desc[j], desc))
    return desc[i:j + 1], j + 1


def parse_method_desc(desc):
    """'(IJLjava/lang/String;[D)V' -> (['I','J','Ljava/lang/String;','[D'], 'V')."""
    try:
        if desc[0] != "(":
            raise ValueError("no '('")
        i, params = 1, []
        while desc[i] != ")":
            t, i = _one_type(desc, i)
            params.append(t)
        ret, end = _one_type(desc, i + 1)
        if end != len(desc):
            raise ValueError("trailing characters")
        return params, ret
    except (ValueError, IndexError) as e:
        raise BytecodeError("bad method descriptor %r: %s" % (desc, e))


def type_slots(t):
    """Local/stack slots of a JVM type string: long/double 2, void 0, else 1."""
    return _PRIM_SLOTS.get(t, 1)


def method_arg_slots(desc):
    return sum(type_slots(p) for p in parse_method_desc(desc)[0])


# ---------------------------------------------------------------- opcodes

_NAMES = (
    "nop aconst_null iconst_m1 iconst_0 iconst_1 iconst_2 iconst_3 iconst_4 iconst_5 lconst_0 lconst_1 "
    "fconst_0 fconst_1 fconst_2 dconst_0 dconst_1 bipush sipush ldc ldc_w ldc2_w iload lload fload dload aload "
    "iload_0 iload_1 iload_2 iload_3 lload_0 lload_1 lload_2 lload_3 fload_0 fload_1 fload_2 fload_3 "
    "dload_0 dload_1 dload_2 dload_3 aload_0 aload_1 aload_2 aload_3 "
    "iaload laload faload daload aaload baload caload saload "
    "istore lstore fstore dstore astore "
    "istore_0 istore_1 istore_2 istore_3 lstore_0 lstore_1 lstore_2 lstore_3 fstore_0 fstore_1 fstore_2 fstore_3 "
    "dstore_0 dstore_1 dstore_2 dstore_3 astore_0 astore_1 astore_2 astore_3 "
    "iastore lastore fastore dastore aastore bastore castore sastore "
    "pop pop2 dup dup_x1 dup_x2 dup2 dup2_x1 dup2_x2 swap "
    "iadd ladd fadd dadd isub lsub fsub dsub imul lmul fmul dmul idiv ldiv fdiv ddiv irem lrem frem drem "
    "ineg lneg fneg dneg ishl lshl ishr lshr iushr lushr iand land ior lor ixor lxor iinc "
    "i2l i2f i2d l2i l2f l2d f2i f2l f2d d2i d2l d2f i2b i2c i2s lcmp fcmpl fcmpg dcmpl dcmpg "
    "ifeq ifne iflt ifge ifgt ifle if_icmpeq if_icmpne if_icmplt if_icmpge if_icmpgt if_icmple "
    "if_acmpeq if_acmpne goto jsr ret tableswitch lookupswitch "
    "ireturn lreturn freturn dreturn areturn return "
    "getstatic putstatic getfield putfield invokevirtual invokespecial invokestatic invokeinterface "
    "invokedynamic new newarray anewarray arraylength athrow checkcast instanceof monitorenter monitorexit "
    "wide multianewarray ifnull ifnonnull goto_w jsr_w"
).split()
assert len(_NAMES) == 202, len(_NAMES)
OPCODES = {n: i for i, n in enumerate(_NAMES)}

_LOCAL_OPS = {"iload", "lload", "fload", "dload", "aload", "istore", "lstore", "fstore", "dstore", "astore", "ret"}
_BRANCH_OPS = {n for n in _NAMES if n.startswith("if") or n in ("goto", "jsr")} - {"iinc"}
_MEMBER_OPS = {"getstatic", "putstatic", "getfield", "putfield",
               "invokevirtual", "invokespecial", "invokestatic", "invokeinterface"}
_CLASS_OPS = {"new", "anewarray", "checkcast", "instanceof"}
_NEWARRAY = {4: "boolean", 5: "char", 6: "float", 7: "double", 8: "byte", 9: "short", 10: "int", 11: "long"}


# ---------------------------------------------------------------- constant pool resolution

class _Pool:
    def __init__(self, cf):
        self.cf = cf

    def entry(self, i):
        cp = self.cf.cp
        if not (0 < i < len(cp)) or cp[i] is None:
            raise ValueError("bad constant pool index %d" % i)
        return cp[i]

    def member(self, i):
        e = self.entry(i)
        if e[0] not in (CP_FIELDREF, CP_METHODREF, CP_IMETHODREF):
            raise ValueError("cp #%d is not a member ref (tag %d)" % (i, e[0]))
        n, d = self.cf.name_and_type(e[2])
        return self.cf.class_name(e[1]), n, d

    def handle(self, i):
        e = self.entry(i)
        if e[0] != CP_METHODHANDLE:
            raise ValueError("cp #%d is not a MethodHandle" % i)
        return MethodHandle(e[1], *self.member(e[2]))

    def const(self, i):
        e = self.entry(i)
        t = e[0]
        if t == CP_INT:
            return Const("int", e[1])
        if t == CP_FLOAT:
            return Const("float", e[1])
        if t == CP_LONG:
            return Const("long", e[1])
        if t == cf_mod.CP_DOUBLE:
            return Const("double", e[1])
        if t == CP_STRING:
            return Const("String", self.cf.utf8(e[1]))
        if t == CP_CLASS:
            return Const("Class", self.cf.utf8(e[1]))
        if t == CP_METHODTYPE:
            return Const("MethodType", self.cf.utf8(e[1]))
        if t == CP_METHODHANDLE:
            return Const("MethodHandle", self.handle(i))
        if t == CP_DYNAMIC:
            n, d = self.cf.name_and_type(e[2])
            return Const("Dynamic", (e[1], n, d))   # (bootstrap index, name, desc)
        raise ValueError("cp #%d (tag %d) is not loadable" % (i, t))


# ---------------------------------------------------------------- code decoding

def decode_code(code, pool):
    """Decode raw bytecode to [(pc, name, operands)]. Raises ValueError with the pc on bad data."""
    out = []
    n = len(code)
    pc = 0

    def need(k, at):
        if at + k > n:
            raise ValueError("truncated instruction at pc %d" % at)

    while pc < n:
        start = pc
        op = code[pc]
        if op >= len(_NAMES) or op in (0xCA, 0xFE, 0xFF) or op > 201:
            raise ValueError("unknown opcode 0x%02x at pc %d" % (op, pc))
        name = _NAMES[op]
        pc += 1
        ops = ()
        if name in _LOCAL_OPS:
            need(1, pc); ops = (code[pc],); pc += 1
        elif name == "iinc":
            need(2, pc); ops = (code[pc], struct.unpack_from(">b", code, pc + 1)[0]); pc += 2
        elif name == "bipush":
            need(1, pc); ops = (struct.unpack_from(">b", code, pc)[0],); pc += 1
        elif name == "sipush":
            need(2, pc); ops = (struct.unpack_from(">h", code, pc)[0],); pc += 2
        elif name == "ldc":
            need(1, pc); ops = (pool.const(code[pc]),); pc += 1
        elif name in ("ldc_w", "ldc2_w"):
            need(2, pc); ops = (pool.const(struct.unpack_from(">H", code, pc)[0]),); pc += 2
        elif name in _BRANCH_OPS:
            need(2, pc); ops = (start + struct.unpack_from(">h", code, pc)[0],); pc += 2
        elif name in ("goto_w", "jsr_w"):
            need(4, pc); ops = (start + struct.unpack_from(">i", code, pc)[0],); pc += 4
        elif name in _MEMBER_OPS:
            need(2, pc); ops = pool.member(struct.unpack_from(">H", code, pc)[0]); pc += 2
            if name == "invokeinterface":
                need(4, start + 1); pc += 2
        elif name == "invokedynamic":
            need(4, pc)
            e = pool.entry(struct.unpack_from(">H", code, pc)[0])
            if e[0] != CP_INDYNAMIC:
                raise ValueError("invokedynamic at pc %d does not reference an InvokeDynamic constant" % start)
            nm, d = pool.cf.name_and_type(e[2])
            ops = (e[1], nm, d); pc += 4
        elif name in _CLASS_OPS:
            need(2, pc); ops = (pool.cf.class_name(struct.unpack_from(">H", code, pc)[0]),); pc += 2
        elif name == "newarray":
            need(1, pc)
            if code[pc] not in _NEWARRAY:
                raise ValueError("bad newarray type %d at pc %d" % (code[pc], start))
            ops = (_NEWARRAY[code[pc]],); pc += 1
        elif name == "multianewarray":
            need(3, pc); ops = (pool.cf.class_name(struct.unpack_from(">H", code, pc)[0]), code[pc + 2]); pc += 3
        elif name == "wide":
            need(1, pc)
            op2 = code[pc]
            name = _NAMES[op2] if op2 < len(_NAMES) else "?"
            if name in _LOCAL_OPS:
                need(3, pc); ops = (struct.unpack_from(">H", code, pc + 1)[0],); pc += 3
            elif name == "iinc":
                need(5, pc)
                ops = (struct.unpack_from(">H", code, pc + 1)[0], struct.unpack_from(">h", code, pc + 3)[0]); pc += 5
            else:
                raise ValueError("bad wide opcode 0x%02x at pc %d" % (op2, start))
        elif name == "tableswitch":
            pc = (pc + 3) & ~3
            need(12, pc)
            dflt, low, high = struct.unpack_from(">iii", code, pc); pc += 12
            if high < low:
                raise ValueError("tableswitch high<low at pc %d" % start)
            cnt = high - low + 1
            need(4 * cnt, pc)
            offs = struct.unpack_from(">%di" % cnt, code, pc); pc += 4 * cnt
            ops = (start + dflt, low, high, [start + o for o in offs])
        elif name == "lookupswitch":
            pc = (pc + 3) & ~3
            need(8, pc)
            dflt, cnt = struct.unpack_from(">ii", code, pc); pc += 8
            if cnt < 0:
                raise ValueError("lookupswitch negative count at pc %d" % start)
            need(8 * cnt, pc)
            pairs = [struct.unpack_from(">ii", code, pc + 8 * k) for k in range(cnt)]; pc += 8 * cnt
            ops = (start + dflt, [(m, start + o) for m, o in pairs])
        out.append((start, name, ops))
    return out


# ---------------------------------------------------------------- class parsing

class _R:
    def __init__(self, b, p):
        self.b, self.p = b, p

    def u1(self):
        v = self.b[self.p]; self.p += 1; return v

    def u2(self):
        v = struct.unpack_from(">H", self.b, self.p)[0]; self.p += 2; return v

    def u4(self):
        v = struct.unpack_from(">I", self.b, self.p)[0]; self.p += 4; return v


def _attrs(r, cf):
    """[(name, start, end)] of an attribute table; leaves r after it."""
    res = []
    for _ in range(r.u2()):
        nm = cf.utf8(r.u2())
        ln = r.u4()
        if r.p + ln > len(r.b):
            raise ValueError("attribute %s overruns the file" % nm)
        res.append((nm, r.p, r.p + ln))
        r.p += ln
    return res


def _parse_code(data, a, b, cf, pool, where):
    r = _R(data, a)
    max_stack, max_locals, clen = r.u2(), r.u2(), r.u4()
    if r.p + clen > b:
        raise ValueError("code_length overruns attribute")
    raw = bytes(data[r.p:r.p + clen])
    r.p += clen
    try:
        ins = decode_code(raw, pool)
    except (ValueError, struct.error) as e:
        raise BytecodeError("%s: %s" % (where, e))
    exc = []
    for _ in range(r.u2()):
        s, e, h, ct = r.u2(), r.u2(), r.u2(), r.u2()
        exc.append(ExceptionEntry(s, e, h, cf.class_name(ct) if ct else None))
    lines = []
    for nm, s, e in _attrs(r, cf):
        if nm == "LineNumberTable":
            lr = _R(data, s)
            lines.extend((lr.u2(), lr.u2()) for _ in range(lr.u2()))
    return CodeInfo(max_stack, max_locals, clen, ins, exc, lines)


def parse_class_bytes(data, jar=""):
    try:
        return _parse(data, jar)
    except BytecodeError:
        raise
    except (cf_mod.ClassFormatError, struct.error, IndexError, ValueError) as e:
        raise BytecodeError("malformed class file: %s" % e)


def _parse(data, jar):
    cf = cf_mod.parse_class(data)
    pool = _Pool(cf)
    ci = ClassInfo()
    ci.jar, ci.major, ci.name, ci.super_name = jar, cf.major, cf.name, cf.super_name
    ci.interfaces, ci.access = list(cf.interfaces), cf.access
    r = _R(data, cf.cp_end + 6)
    r.p += 2 * len(cf.interfaces) + 2
    for _ in range(r.u2()):
        acc, nm, desc = r.u2(), cf.utf8(r.u2()), cf.utf8(r.u2())
        cv = None
        for an, s, e in _attrs(r, cf):
            if an == "ConstantValue":
                try:
                    cv = pool.const(struct.unpack_from(">H", data, s)[0])
                except ValueError as ex:
                    raise BytecodeError("%s.%s: %s" % (ci.name, nm, ex))
        ci.fields.append(FieldInfo(nm, desc, acc, cv))
    for _ in range(r.u2()):
        acc, nm, desc = r.u2(), cf.utf8(r.u2()), cf.utf8(r.u2())
        code = None
        for an, s, e in _attrs(r, cf):
            if an == "Code":
                try:
                    code = _parse_code(data, s, e, cf, pool, "%s.%s%s" % (ci.name, nm, desc))
                except BytecodeError:
                    raise
                except (ValueError, struct.error, IndexError) as ex:
                    raise BytecodeError("%s.%s%s: %s" % (ci.name, nm, desc, ex))
        ci.methods.append(MethodInfo(nm, desc, acc, code))
    for an, s, e in _attrs(r, cf):
        try:
            if an == "BootstrapMethods":
                br = _R(data, s)
                for _ in range(br.u2()):
                    h = pool.handle(br.u2())
                    args = [pool.const(br.u2()) for _ in range(br.u2())]
                    ci.bootstrap_methods.append(BootstrapMethod(h, args))
            elif an == "InnerClasses":
                ir = _R(data, s)
                for _ in range(ir.u2()):
                    i, o, n, a = ir.u2(), ir.u2(), ir.u2(), ir.u2()
                    ci.inner_classes.append((cf.class_name(i), cf.class_name(o), cf.utf8(n) if n else None, a))
        except (ValueError, struct.error, IndexError) as ex:
            raise BytecodeError("%s: %s attribute: %s" % (ci.name, an, ex))
    return ci


def load_jar(path):
    """All classes of a jar plus nested jars in META-INF/jars/*.jar; ClassInfo.jar names the nested jar
    ("" for the outer one). module-info and META-INF/versions/ entries are skipped."""
    import io
    out = []

    def scan(z, label):
        for n in z.namelist():
            if n.endswith(".class") and not n.startswith("META-INF/versions/") and not n.endswith("module-info.class"):
                try:
                    out.append(parse_class_bytes(z.read(n), label))
                except BytecodeError as e:
                    raise BytecodeError("%s (%s%s): %s" % (n, path, "!" + label if label else "", e))

    with zipfile.ZipFile(path) as z:
        scan(z, "")
        for n in z.namelist():
            if n.startswith("META-INF/jars/") and n.endswith(".jar"):
                with zipfile.ZipFile(io.BytesIO(z.read(n))) as nz:
                    scan(nz, n)
    return out
