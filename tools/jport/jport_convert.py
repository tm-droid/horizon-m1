"""jport convert, analysis half: program loading, reference resolution (`--check`) and per-method dataflow.

    python3 tools/jport/jport_convert.py --check <jar or folder> [--mc 1.21.11]

Public API
  load_program(jar, mc) -> Program            all classes of the jar + nested jars, remapped to Mojang names
  load_coverage(root=None) -> Coverage        merges every tools/jport/rust/**/coverage.json (missing = empty)
  resolve(program, coverage) -> Resolution    InProgram | Library | Missing for every reference
  analyze(program, cls, method, coverage=None) -> MethodIR     basic blocks + verifier-style typing
  ConvertError(class, method, pc, msg)

Types: VT(kind, arg) with kind in int float long double ref null uninit uninitThis top. `ref` arg is an internal
class name ("java/lang/String") or an array descriptor ("[I", "[Ljava/lang/String;"); `uninit` arg is the pc of the
`new`. boolean/byte/char/short are `int`; the narrower type is in `def_decl` / `MethodIR.var_decl`.
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import sys
from collections import Counter
from typing import NamedTuple

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import jport_bytecode as bc  # noqa: E402
import jport_mappings as mp  # noqa: E402

OBJECT = "java/lang/Object"
THROWABLE = "java/lang/Throwable"
ACC_STATIC, ACC_INTERFACE, ACC_ABSTRACT = 0x8, 0x200, 0x400
SUPPORTED_BSM = {("java/lang/invoke/LambdaMetafactory", "metafactory"),
                 ("java/lang/invoke/LambdaMetafactory", "altMetafactory"),
                 ("java/lang/invoke/StringConcatFactory", "makeConcatWithConstants")}


class ConvertError(Exception):
    def __init__(self, cls, method, pc, msg):
        self.cls, self.method, self.pc, self.msg = cls, method, pc, msg
        super().__init__("%s.%s @%s: %s" % (cls, method, pc, msg))


# ------------------------------------------------------------------ program loading

def _rc(table, n):
    if table is None:
        return n
    return mp._desc(table, n) if n.startswith("[") else table["_cslash"].get(n, n)


def _rd(table, d):
    return d if table is None else mp._desc(table, d)


def _rm(table, kind, o, n, d):
    return (o, n, d) if table is None else mp.remap_member(table, kind, o, n, d)


def _remap_handle(table, h):
    kind = "field" if h.kind <= 4 else "method"
    return bc.MethodHandle(h.kind, *_rm(table, kind, h.owner, h.name, h.desc))


def _remap_const(table, c):
    if c.kind == "Class":
        return bc.Const("Class", _rc(table, c.value))
    if c.kind == "MethodType":
        return bc.Const("MethodType", _rd(table, c.value))
    if c.kind == "MethodHandle":
        return bc.Const("MethodHandle", _remap_handle(table, c.value))
    return c


def _remap_insn(table, ci, ins):
    pc, op, ops = ins
    if op in ("getstatic", "putstatic", "getfield", "putfield"):
        ops = _rm(table, "field", *ops)
    elif op in ("invokevirtual", "invokespecial", "invokestatic", "invokeinterface"):
        ops = _rm(table, "method", *ops)
    elif op in ("new", "anewarray", "checkcast", "instanceof"):
        ops = (_rc(table, ops[0]),)
    elif op == "multianewarray":
        ops = (_rc(table, ops[0]), ops[1])
    elif op in ("ldc", "ldc_w", "ldc2_w"):
        ops = (_remap_const(table, ops[0]),)
    elif op == "invokedynamic":
        idx, name, desc = ops
        bsm = ci.bootstrap_methods[idx]
        if table is not None and bsm.args and isinstance(bsm.args[0], bc.Const) and bsm.args[0].kind == "MethodType":
            ret = bc.parse_method_desc(desc)[1]
            if ret.startswith("L"):
                name = mp.remap_member(table, "method", ret[1:-1], name, bsm.args[0].value)[1]
        ops = (idx, name, _rd(table, desc))
    return (pc, op, ops)


def _remap_class(table, ci):
    own = ci.name
    for m in ci.methods:
        if m.code:
            m.code.instructions = [_remap_insn(table, ci, i) for i in m.code.instructions]
            m.code.exceptions = [bc.ExceptionEntry(e.start, e.end, e.handler,
                                                   _rc(table, e.catch) if e.catch else None)
                                 for e in m.code.exceptions]
        _o, m.name, m.desc = _rm(table, "method", own, m.name, m.desc)
    for f in ci.fields:
        _o, f.name, f.desc = _rm(table, "field", own, f.name, f.desc)
    ci.bootstrap_methods = [bc.BootstrapMethod(_remap_handle(table, b.handle),
                                               [_remap_const(table, a) if isinstance(a, bc.Const) else a
                                                for a in b.args]) for b in ci.bootstrap_methods]
    ci.inner_classes = [(_rc(table, i), _rc(table, o) if o else None, n, a) for i, o, n, a in ci.inner_classes]
    ci.name = _rc(table, ci.name)
    ci.super_name = _rc(table, ci.super_name) if ci.super_name else None
    ci.interfaces = [_rc(table, i) for i in ci.interfaces]


class Program:
    """The mod's own ("program") classes, in Mojang names."""

    def __init__(self, classes, table=None):
        self.classes = {c.name: c for c in classes}
        self.table = table

    def is_program(self, name):
        return name in self.classes

    def find_method(self, cls, name, desc):
        c = self.classes.get(cls)
        return next((m for m in c.methods if m.name == name and m.desc == desc), None) if c else None

    def find_field(self, cls, name, desc):
        c = self.classes.get(cls)
        return next((f for f in c.fields if f.name == name and f.desc == desc), None) if c else None

    def subclasses(self, name):
        """Direct program subclasses and implementors of `name`."""
        return [c.name for c in self.classes.values() if c.super_name == name or name in c.interfaces]


def load_program(jar_path, mc="1.21.11", table="auto"):
    table = mp.load(mc) if table == "auto" else table
    classes = bc.load_jar(jar_path)
    for c in classes:
        _remap_class(table, c)
    return Program(classes, table)


# ------------------------------------------------------------------ coverage

def parse_member_key(k):
    owner, rest = k.split(".", 1)
    i = min(p for p in (rest.find("("), rest.find(":")) if p >= 0)
    if rest[i] == ":":
        return owner, rest[:i], rest[i + 1:]
    return owner, rest[:i], rest[i:]


class Coverage:
    def __init__(self, classes=None, members=None):
        self.classes = {k: (v if isinstance(v, dict) else {"rust": v}) for k, v in (classes or {}).items()}
        self.members = {}
        for k, v in (members or {}).items():
            self.members[parse_member_key(k)] = v if isinstance(v, dict) else {"rust": v}

    def merge(self, data):
        other = Coverage(data.get("classes"), data.get("members"))
        self.classes.update(other.classes)
        self.members.update(other.members)


def load_coverage(root=None):
    root = root or os.path.join(os.path.dirname(os.path.abspath(__file__)), "rust")
    cov = Coverage()
    for p in sorted(glob.glob(os.path.join(root, "**", "coverage.json"), recursive=True)):
        with open(p) as f:
            cov.merge(json.load(f))
    return cov


# ------------------------------------------------------------------ hierarchy

class Hier:
    def __init__(self, program, coverage):
        self.p, self.c = program, coverage
        self._lub = {}

    def super_of(self, n):
        if n == OBJECT:
            return None
        pc = self.p.classes.get(n)
        if pc:
            return pc.super_name or OBJECT
        return (self.c.classes.get(n) or {}).get("super") or OBJECT

    def interfaces_of(self, n):
        pc = self.p.classes.get(n)
        return list(pc.interfaces) if pc else list((self.c.classes.get(n) or {}).get("interfaces") or [])

    def is_interface(self, n):
        pc = self.p.classes.get(n)
        return bool(pc.access & ACC_INTERFACE) if pc else bool((self.c.classes.get(n) or {}).get("interface"))

    def chain(self, n):
        out, seen = [], set()
        while n and n not in seen:
            out.append(n)
            seen.add(n)
            n = self.super_of(n)
        if OBJECT not in seen:
            out.append(OBJECT)
        return out

    def all_interfaces(self, n):
        out, work = [], [i for c in self.chain(n) for i in self.interfaces_of(c)]
        while work:
            i = work.pop(0)
            if i not in out:
                out.append(i)
                work.extend(self.interfaces_of(i))
        return out

    def is_subtype(self, a, b):
        return b == OBJECT or b in self.chain(a) or b in self.all_interfaces(a)

    def lub(self, a, b):
        """Verifier-style merge of two ref type names (class names or array descriptors)."""
        if a == b:
            return a
        key = (a, b)
        if key not in self._lub:
            self._lub[key] = self._lub_calc(a, b)
        return self._lub[key]

    def _lub_calc(self, a, b):
        if a.startswith("[") or b.startswith("["):
            if a.startswith("[") and b.startswith("["):
                ea, eb = a[1:], b[1:]
                if ea.startswith("L") and eb.startswith("L"):
                    return "[L%s;" % self.lub(ea[1:-1], eb[1:-1])
                if ea.startswith("[") and eb.startswith("["):
                    r = self.lub(ea, eb)
                    return "[" + r if r.startswith("[") else "[L%s;" % r
            return OBJECT
        if self.is_interface(a) or self.is_interface(b):
            return OBJECT
        ca = self.chain(a)
        return next((x for x in self.chain(b) if x in ca), OBJECT)


# ------------------------------------------------------------------ resolution

class InProgram(NamedTuple):
    cls: str
    member: object     # MethodInfo | FieldInfo | None (class)


class Library(NamedTuple):
    entry: dict        # coverage row plus "owner" (declaring class) and, for members, "name"/"desc"


class Missing(NamedTuple):
    reason: str


class Resolution:
    """results: {key: InProgram|Library|Missing}; keys ("class", n) ("method"|"field", owner, name, desc)
    ("indy", bsm_owner, bsm_name). `where` maps a key to the program classes that use it."""

    def __init__(self):
        self.results, self.where = {}, {}

    def missing(self):
        return [(k, r.reason) for k, r in self.results.items() if isinstance(r, Missing)]

    def method(self, owner, name, desc):
        return self.results.get(("method", owner, name, desc))

    def field(self, owner, name, desc):
        return self.results.get(("field", owner, name, desc))

    def cls(self, name):
        return self.results.get(("class", name))


def key_str(k):
    if k[0] == "class":
        return k[1]
    if k[0] == "field":
        return "%s.%s:%s" % k[1:]
    if k[0] == "indy":
        return "indy %s.%s" % k[1:]
    return "%s.%s%s" % k[1:]


class Resolver:
    def __init__(self, program, coverage):
        self.p, self.c, self.h = program, coverage, Hier(program, coverage)

    def _declared(self, n, kind, name, desc):
        if n in self.p.classes:
            m = (self.p.find_method if kind == "method" else self.p.find_field)(n, name, desc)
            return InProgram(n, m) if m else None
        row = self.c.members.get((n, name, desc))
        if row is not None and (row.get("kind") in ("field", "static_field")) == (kind == "field"):
            return Library(dict(row, owner=n, name=name, desc=desc))
        return None

    def resolve_class(self, n):
        if n.startswith("["):
            return Library({"builtin": "array", "name": n})
        if n in self.p.classes:
            return InProgram(n, None)
        row = self.c.classes.get(n)
        return Library(dict(row, name=n)) if row is not None else Missing("class %s not covered" % n)

    def resolve_member(self, kind, owner, name, desc):
        if owner.startswith("["):
            if name == "clone" and kind == "method":
                return Library({"builtin": "array.clone", "owner": owner, "name": name, "desc": desc})
            owner = OBJECT
        if name == "<init>":
            r = self._declared(owner, kind, name, desc)
            return r or Missing("constructor %s.<init>%s not covered" % (owner, desc))
        for n in self.h.chain(owner):
            r = self._declared(n, kind, name, desc)
            if r:
                return r
        found = []
        for i in self.h.all_interfaces(owner):
            r = self._declared(i, kind, name, desc)
            if r:
                found.append((i, r))
        for i, r in found:
            if not any(j != i and self.h.is_subtype(j, i) for j, _ in found):
                return r
        what = "field %s.%s:%s" % (owner, name, desc) if kind == "field" else "method %s.%s%s" % (owner, name, desc)
        return Missing(what + " not covered")


def _class_refs_of_const(c):
    if isinstance(c, bc.Const) and c.kind == "Class":
        yield c.value


def collect_refs(ci):
    """Set of keys a class makes: classes, fields, methods, indy bootstraps."""
    refs = set()
    if ci.super_name:
        refs.add(("class", ci.super_name))
    refs.update(("class", i) for i in ci.interfaces)

    def handle(h):
        refs.add(("field" if h.kind <= 4 else "method", h.owner, h.name, h.desc))

    for m in ci.methods:
        if not m.code:
            continue
        for e in m.code.exceptions:
            if e.catch:
                refs.add(("class", e.catch))
        for _pc, op, ops in m.code.instructions:
            if op in ("getstatic", "putstatic", "getfield", "putfield"):
                refs.add(("field",) + tuple(ops))
            elif op in ("invokevirtual", "invokespecial", "invokestatic", "invokeinterface"):
                refs.add(("method",) + tuple(ops))
            elif op in ("new", "anewarray", "checkcast", "instanceof", "multianewarray"):
                refs.add(("class", ops[0]))
            elif op in ("ldc", "ldc_w", "ldc2_w"):
                c = ops[0]
                if c.kind == "Class":
                    refs.add(("class", c.value))
                elif c.kind == "MethodHandle":
                    handle(c.value)
                elif c.kind == "Dynamic":
                    refs.add(("indy", "ldc-dynamic", c.value[1]))
            elif op == "invokedynamic":
                h = ci.bootstrap_methods[ops[0]].handle
                refs.add(("indy", h.owner, h.name))
                if (h.owner, h.name) in SUPPORTED_BSM:
                    for a in ci.bootstrap_methods[ops[0]].args:
                        if isinstance(a, bc.Const) and a.kind == "MethodHandle":
                            handle(a.value)
                        for n in _class_refs_of_const(a):
                            refs.add(("class", n))
                    ret = bc.parse_method_desc(ops[2])[1]
                    if ret.startswith("L"):
                        refs.add(("class", ret[1:-1]))
    return refs


def resolve(program, coverage):
    rv = Resolver(program, coverage)
    res = Resolution()
    for ci in program.classes.values():
        for k in collect_refs(ci):
            res.where.setdefault(k, set()).add(ci.name)
            if k in res.results:
                continue
            if k[0] == "class":
                res.results[k] = rv.resolve_class(k[1])
            elif k[0] == "indy":
                ok = (k[1], k[2]) in SUPPORTED_BSM
                res.results[k] = Library({"builtin": "indy", "name": k[2]}) if ok else \
                    Missing("invokedynamic bootstrap %s.%s unsupported" % (k[1], k[2]))
            else:
                res.results[k] = rv.resolve_member(*k)
    return res


# ------------------------------------------------------------------ typing

class VT(NamedTuple):
    kind: str
    arg: object = None


INT, FLOAT, LONG, DOUBLE, NULL, TOP = VT("int"), VT("float"), VT("long"), VT("double"), VT("null"), VT("top")
KL = {"int": "i", "long": "j", "float": "f", "double": "d", "ref": "r", "null": "r", "uninit": "r", "uninitThis": "r"}
_PRIM_VT = {"Z": INT, "B": INT, "C": INT, "S": INT, "I": INT, "J": LONG, "F": FLOAT, "D": DOUBLE}
_NEWARRAY_DESC = {"boolean": "[Z", "char": "[C", "float": "[F", "double": "[D", "byte": "[B", "short": "[S",
                  "int": "[I", "long": "[J"}


def ref(n):
    return VT("ref", n)


def desc_vt(d):
    if d[0] in _PRIM_VT:
        return _PRIM_VT[d[0]]
    return ref(d if d[0] == "[" else d[1:-1])


def _cat2(v):
    return v.kind in ("long", "double")


def _is_refish(v):
    return v.kind in ("ref", "null", "uninit", "uninitThis")


class Block:
    def __init__(self, id, start, end):
        self.id, self.start, self.end = id, start, end        # pcs [start, end)
        self.pcs, self.succs, self.exc_succs, self.preds = [], [], [], []
        self.reachable = False
        self.entry_locals = self.entry_stack = None            # VT tuples at block entry

    def __repr__(self):
        return "Block(%d, %d-%d, succs=%s, exc=%s)" % (self.id, self.start, self.end, self.succs, self.exc_succs)


class InsnIR:
    """Per instruction. `op` is normalized: iload_2 -> op "iload", operands (2,). Names: locals `l{slot}_{k}`,
    stack `s{depth}_{k}`, k in i j f d r (depth = index in the value stack; a long counts as one value).
    uses/defs list every variable read/written in operand order (a load: uses [local], defs [stack]).
    Stack-shuffling ops (dup*, swap) have no uses/defs, only `moves`: [(dst, src)] with parallel semantics."""

    def __init__(self, pc, op, operands):
        self.pc, self.op, self.operands = pc, op, operands
        self.stack_before = self.stack_after = self.locals_before = ()
        self.uses, self.defs, self.use_types, self.def_types, self.def_decl = [], [], [], [], []
        self.moves = []
        self.decl = None            # descriptor of the element/field/method this op touches (baload: [Z vs [B)
        self.new_pc = None          # invokespecial <init> on uninit(new_pc): the construction this call completes
        self.ctor_kind = None       # "new" | "super" | "this"
        self.constructed = []       # vars (still on stack/in locals) that now hold the constructed ref


class MethodIR:
    def __init__(self, cls, method):
        self.cls, self.method = cls, method
        self.name, self.desc = method.name, method.desc
        self.is_static = bool(method.access & ACC_STATIC)
        self.blocks, self.insns, self.order = [], {}, []
        self.handlers = []          # (start, end, handler_block_id, catch_type)
        self.block_of = {}          # pc -> block id
        self.new_pairs = {}         # new pc -> [invokespecial <init> pcs]
        self.new_class = {}         # new pc -> class name
        self.params = []            # (var, VT, declared descriptor); slot 0 is `this` for instance methods
        self.var_kinds = {}         # var name -> k
        self.var_decl = {}          # param var -> declared descriptor (Z/B/C/S for narrow ints)


class _Analyzer:
    def __init__(self, program, coverage, cls, method):
        self.p, self.cls, self.m = program, cls, method
        self.h = Hier(program, coverage)
        self.code = method.code
        self.ir = MethodIR(cls, method)

    def err(self, pc, msg):
        return ConvertError(self.cls.name, self.m.name + self.m.desc, pc, msg)

    # -- blocks
    def build_blocks(self):
        ins = self.code.instructions
        leaders = {0}
        for i, (pc, op, ops) in enumerate(ins):
            nxt = ins[i + 1][0] if i + 1 < len(ins) else None
            if op in ("jsr", "jsr_w", "ret"):
                raise self.err(pc, "unsupported instruction %s" % op)
            if op == "tableswitch":
                leaders.update([ops[0]] + list(ops[3]))
            elif op == "lookupswitch":
                leaders.update([ops[0]] + [t for _, t in ops[1]])
            elif op in ("goto", "goto_w") or op.startswith("if"):
                leaders.add(ops[0])
            if nxt is not None and (op in ("goto", "goto_w", "tableswitch", "lookupswitch", "athrow") or
                                    op.startswith("if") or op.endswith("return") or op == "return"):
                leaders.add(nxt)
        for e in self.code.exceptions:
            leaders.update((e.start, e.handler))
            if e.end < self.code.code_length:
                leaders.add(e.end)
        starts = sorted(l for l in leaders if l < self.code.code_length)
        blocks = self.ir.blocks
        for i, s in enumerate(starts):
            blocks.append(Block(i, s, starts[i + 1] if i + 1 < len(starts) else self.code.code_length))
        by_start = {b.start: b for b in blocks}
        bi = 0
        for pc, op, ops in ins:
            while pc >= blocks[bi].end:
                bi += 1
            blocks[bi].pcs.append(pc)
            self.ir.block_of[pc] = bi
        for b in blocks:
            pc = b.pcs[-1]
            op, ops = next(x for x in (ins[self._idx[pc]],))[1:]
            if op in ("goto", "goto_w"):
                t = [ops[0]]
            elif op.startswith("if"):
                t = [ops[0], b.end]
            elif op == "tableswitch":
                t = [ops[0]] + list(ops[3])
            elif op == "lookupswitch":
                t = [ops[0]] + [x for _, x in ops[1]]
            elif op in ("athrow", "return") or op.endswith("return"):
                t = []
            else:
                t = [b.end]
            for x in t:
                if x not in by_start:
                    raise self.err(pc, "branch to %d is not an instruction start" % x)
                s = by_start[x].id
                if s not in b.succs:
                    b.succs.append(s)
            for e in self.code.exceptions:
                if b.start < e.end and e.start < b.end:
                    h = by_start[e.handler].id
                    if h not in b.exc_succs:
                        b.exc_succs.append(h)
        for b in blocks:
            for s in b.succs + b.exc_succs:
                blocks[s].preds.append(b.id)
        for e in self.code.exceptions:
            self.ir.handlers.append((e.start, e.end, by_start[e.handler].id, e.catch))

    # -- state
    def initial(self):
        m, ir = self.m, self.ir
        locs = [TOP] * max(self.code.max_locals, 1)
        slot = 0
        if not ir.is_static:
            v = VT("uninitThis") if m.name == "<init>" else ref(self.cls.name)
            locs[0] = v
            ir.params.append(("l0_r", v, None))
            ir.var_kinds["l0_r"] = "r"
            slot = 1
        for d in bc.parse_method_desc(m.desc)[0]:
            v = desc_vt(d)
            if slot >= len(locs):
                raise self.err(0, "max_locals too small for parameters")
            locs[slot] = v
            name = "l%d_%s" % (slot, KL[v.kind])
            ir.params.append((name, v, d))
            ir.var_kinds[name] = KL[v.kind]
            if d in "ZBCS":
                ir.var_decl[name] = d
            slot += bc.type_slots(d)
        return tuple(locs), ()

    def merge_vt(self, a, b, stack):
        if a == b:
            return a
        if a.kind in ("ref", "null") and b.kind in ("ref", "null"):
            if a.kind == "null":
                return b
            if b.kind == "null":
                return a
            return ref(self.h.lub(a.arg, b.arg))
        return None if stack else TOP

    def merge_state(self, old, new, pc):
        if old is None:
            return new, True
        ol, os_ = old
        nl, ns = new
        if len(os_) != len(ns):
            raise self.err(pc, "stack depth mismatch at merge (%d vs %d)" % (len(os_), len(ns)))
        st = []
        for a, b in zip(os_, ns):
            v = self.merge_vt(a, b, True)
            if v is None:
                raise self.err(pc, "incompatible stack types at merge: %s vs %s" % (a, b))
            st.append(v)
        lc = tuple(self.merge_vt(a, b, False) for a, b in zip(ol, nl))
        res = (lc, tuple(st))
        return res, res != old

    # -- the interpreter
    def run_block(self, b, state, entry, work, rec):
        locs, stack = list(state[0]), list(state[1])
        ins = self.code.instructions
        for pc in b.pcs:
            _pc, op, ops = ins[self._idx[pc]]
            for e in self.code.exceptions:
                if e.start <= pc < e.end:
                    hb = self._by_start[e.handler]
                    new = (tuple(locs), (ref(e.catch or THROWABLE),))
                    entry[hb], ch = self.merge_state(entry.get(hb), new, pc)
                    if ch:
                        work.append(hb)
            ir = InsnIR(pc, op, ops) if rec else None
            if rec:
                ir.stack_before, ir.locals_before = tuple(stack), tuple(locs)
            try:
                self.exec(pc, op, ops, locs, stack, ir)
            except IndexError:
                raise self.err(pc, "operand stack underflow or bad local index")
            if rec:
                ir.stack_after = tuple(stack)
                self.ir.insns[pc] = ir
                self.ir.order.append(pc)
        return tuple(locs), tuple(stack)

    def exec(self, pc, op, ops, locs, stack, ir):
        uses, defs = [], []          # uses collected in pop order
        utypes = []
        irr = self.ir

        def pop():
            v = stack.pop()
            uses.append("s%d_%s" % (len(stack), KL[v.kind]))
            utypes.append(v)
            return v

        def need(v, *kinds):
            if v.kind not in kinds:
                raise self.err(pc, "%s expects %s, found %s" % (op, "/".join(kinds), v))

        def push(v, decl=None):
            name = "s%d_%s" % (len(stack), KL[v.kind])
            stack.append(v)
            irr.var_kinds[name] = KL[v.kind]
            defs.append((name, v, decl))

        def lname(slot, v):
            n = "l%d_%s" % (slot, KL[v.kind])
            irr.var_kinds[n] = KL[v.kind]
            return n

        base, slot = op, None
        if "_" in op and op[-1].isdigit() and op[:-2] in ("iload", "lload", "fload", "dload", "aload", "istore",
                                                         "lstore", "fstore", "dstore", "astore"):
            base, slot = op[:-2], int(op[-1])
            if ir:
                ir.op, ir.operands = base, (slot,)
        elif op in ("iload", "lload", "fload", "dload", "aload", "istore", "lstore", "fstore", "dstore", "astore"):
            slot = ops[0]
        local_use = None
        extra_def = None

        if op in ("nop",):
            pass
        elif op == "aconst_null":
            push(NULL)
        elif op.startswith("iconst") or op in ("bipush", "sipush"):
            push(INT)
        elif op.startswith("lconst"):
            push(LONG)
        elif op.startswith("fconst"):
            push(FLOAT)
        elif op.startswith("dconst"):
            push(DOUBLE)
        elif op in ("ldc", "ldc_w", "ldc2_w"):
            c = ops[0]
            t = {"int": INT, "float": FLOAT, "long": LONG, "double": DOUBLE,
                 "String": ref("java/lang/String"), "Class": ref("java/lang/Class"),
                 "MethodType": ref("java/lang/invoke/MethodType"),
                 "MethodHandle": ref("java/lang/invoke/MethodHandle")}.get(c.kind)
            if t is None:
                raise self.err(pc, "unsupported constant kind %s" % c.kind)
            push(t)
        elif base in ("iload", "lload", "fload", "dload", "aload"):
            want = {"iload": INT, "lload": LONG, "fload": FLOAT, "dload": DOUBLE}.get(base)
            v = locs[slot]
            if want is not None and v != want or want is None and not _is_refish(v):
                raise self.err(pc, "%s of slot %d which holds %s" % (base, slot, v))
            local_use = (lname(slot, v), v)
            push(v)
        elif base in ("istore", "lstore", "fstore", "dstore", "astore"):
            v = pop()
            if base == "astore":
                need(v, "ref", "null", "uninit", "uninitThis")
            else:
                need(v, {"istore": "int", "lstore": "long", "fstore": "float", "dstore": "double"}[base])
            if slot > 0 and _cat2(locs[slot - 1]):
                locs[slot - 1] = TOP
            locs[slot] = v
            if _cat2(v):
                locs[slot + 1] = TOP
            extra_def = (lname(slot, v), v)
        elif op == "iinc":
            need(locs[ops[0]], "int")
            n = lname(ops[0], INT)
            local_use = (n, INT)
            extra_def = (n, INT)
        elif op in ("iaload", "laload", "faload", "daload", "aaload", "baload", "caload", "saload"):
            pop()
            a = pop()
            need(a, "ref", "null")
            if op == "aaload":
                if a.kind == "null":
                    push(NULL)
                elif a.arg.startswith("[") and len(a.arg) > 1:
                    e = a.arg[1:]
                    push(desc_vt(e), e)
                else:
                    raise self.err(pc, "aaload on %s" % (a,))
            else:
                t = {"i": INT, "l": LONG, "f": FLOAT, "d": DOUBLE, "b": INT, "c": INT, "s": INT}[op[0]]
                decl = {"b": "Z" if a.kind == "ref" and a.arg == "[Z" else "B", "c": "C", "s": "S"}.get(op[0])
                push(t, decl)
                if ir:
                    ir.decl = decl
        elif op in ("iastore", "lastore", "fastore", "dastore", "aastore", "bastore", "castore", "sastore"):
            pop()
            pop()
            a = pop()
            if op == "bastore" and ir:
                ir.decl = "Z" if a.kind == "ref" and a.arg == "[Z" else "B"
        elif op == "pop":
            if _cat2(stack[-1]):
                raise self.err(pc, "pop of a category 2 value")
            pop()
        elif op == "pop2":
            if _cat2(stack[-1]):
                pop()
            else:
                pop()
                pop()
        elif op in ("dup", "dup_x1", "dup_x2", "dup2", "dup2_x1", "dup2_x2", "swap"):
            self.shuffle(pc, op, stack, ir)
        elif op in _CONV:
            a, r = _CONV[op]
            need(pop(), a.kind)
            push(r, {"i2b": "B", "i2c": "C", "i2s": "S"}.get(op))
        elif op in ("lcmp", "fcmpl", "fcmpg", "dcmpl", "dcmpg"):
            t = {"l": "long", "f": "float", "d": "double"}[op[0]]
            need(pop(), t)
            need(pop(), t)
            push(INT)
        elif len(op) > 1 and op[0] in "ilfd" and op[1:] in ("add", "sub", "mul", "div", "rem", "and", "or", "xor"):
            t = {"i": INT, "l": LONG, "f": FLOAT, "d": DOUBLE}[op[0]]
            need(pop(), t.kind)
            need(pop(), t.kind)
            push(t)
        elif len(op) > 1 and op[0] in "ilfd" and op[1:] == "neg":
            t = {"i": INT, "l": LONG, "f": FLOAT, "d": DOUBLE}[op[0]]
            need(pop(), t.kind)
            push(t)
        elif op in ("ishl", "ishr", "iushr", "lshl", "lshr", "lushr"):
            need(pop(), "int")
            t = INT if op[0] == "i" else LONG
            need(pop(), t.kind)
            push(t)
        elif op in ("ifeq", "ifne", "iflt", "ifge", "ifgt", "ifle", "tableswitch", "lookupswitch"):
            need(pop(), "int")
        elif op.startswith("if_icmp"):
            need(pop(), "int")
            need(pop(), "int")
        elif op in ("if_acmpeq", "if_acmpne"):
            for _ in range(2):
                v = pop()
                if not _is_refish(v):
                    raise self.err(pc, "%s on %s" % (op, v))
        elif op in ("ifnull", "ifnonnull"):
            v = pop()
            if not _is_refish(v):
                raise self.err(pc, "%s on %s" % (op, v))
        elif op in ("goto", "goto_w"):
            pass
        elif op in ("ireturn", "lreturn", "freturn", "dreturn", "areturn"):
            pop()
        elif op == "return":
            pass
        elif op == "athrow":
            need(pop(), "ref", "null")
        elif op in ("getstatic", "getfield"):
            if op == "getfield":
                need(pop(), "ref", "null", "uninitThis")
            push(desc_vt(ops[2]), ops[2])
            if ir:
                ir.decl = ops[2]
        elif op in ("putstatic", "putfield"):
            pop()
            if op == "putfield":
                need(pop(), "ref", "null", "uninitThis")
            if ir:
                ir.decl = ops[2]
        elif op in ("invokevirtual", "invokespecial", "invokestatic", "invokeinterface", "invokedynamic"):
            self.invoke(pc, op, ops, locs, stack, ir, pop, push, uses, utypes)
        elif op == "new":
            if ops[0].startswith("["):
                raise self.err(pc, "new of an array type")
            irr.new_class[pc] = ops[0]
            push(VT("uninit", pc))
        elif op == "newarray":
            need(pop(), "int")
            push(ref(_NEWARRAY_DESC[ops[0]]))
        elif op == "anewarray":
            need(pop(), "int")
            c = ops[0]
            push(ref("[" + (c if c.startswith("[") else "L%s;" % c)))
        elif op == "multianewarray":
            for _ in range(ops[1]):
                need(pop(), "int")
            push(ref(ops[0]))
        elif op == "arraylength":
            need(pop(), "ref", "null")
            push(INT)
        elif op == "checkcast":
            need(pop(), "ref", "null")
            push(ref(ops[0]))
        elif op == "instanceof":
            need(pop(), "ref", "null")
            push(INT)
        elif op in ("monitorenter", "monitorexit"):
            need(pop(), "ref", "null")
        else:
            raise self.err(pc, "unsupported instruction %s" % op)

        if ir:
            ir.uses = list(reversed(uses))
            ir.use_types = list(reversed(utypes))
            if local_use:
                ir.uses.insert(0, local_use[0])
                ir.use_types.insert(0, local_use[1])
            for n, v, d in defs:
                ir.defs.append(n)
                ir.def_types.append(v)
                ir.def_decl.append(d)
            if extra_def:
                ir.defs.append(extra_def[0])
                ir.def_types.append(extra_def[1])
                ir.def_decl.append(None)

    def shuffle(self, pc, op, stack, ir):
        # (values taken from the top, output order as indices into them, bottom first)
        def cat(i):
            return 2 if _cat2(stack[-1 - i]) else 1
        if op == "dup":
            n, out = 1, [0, 0]
        elif op == "swap":
            n, out = 2, [1, 0]
        elif op == "dup_x1":
            n, out = 2, [1, 0, 1]
        elif op == "dup_x2":
            n, out = (2, [1, 0, 1]) if cat(1) == 2 else (3, [2, 0, 1, 2])
        elif op == "dup2":
            n, out = (1, [0, 0]) if cat(0) == 2 else (2, [0, 1, 0, 1])
        elif op == "dup2_x1":
            n, out = (2, [1, 0, 1]) if cat(0) == 2 else (3, [1, 2, 0, 1, 2])
        else:  # dup2_x2
            if cat(0) == 2:
                n, out = (2, [1, 0, 1]) if cat(1) == 2 else (3, [2, 0, 1, 2])
            elif cat(2) == 2:
                n, out = 3, [1, 2, 0, 1, 2]
            else:
                n, out = 4, [2, 3, 0, 1, 2, 3]
        if len(stack) < n:
            raise self.err(pc, "operand stack underflow")
        base = len(stack) - n
        taken = stack[base:]
        srcs = [("s%d_%s" % (base + i, KL[v.kind])) for i, v in enumerate(taken)]
        del stack[base:]
        for j, i in enumerate(out):
            v = taken[i]
            name = "s%d_%s" % (base + j, KL[v.kind])
            self.ir.var_kinds[name] = KL[v.kind]
            if ir and name != srcs[i]:
                ir.moves.append((name, srcs[i]))
            stack.append(v)

    def invoke(self, pc, op, ops, locs, stack, ir, pop, push, uses, utypes):
        if op == "invokedynamic":
            desc = ops[2]
        else:
            desc = ops[2]
        params, ret = bc.parse_method_desc(desc)
        args = [pop() for _ in params][::-1]
        for a, d in zip(args, params):
            want = desc_vt(d)
            if a.kind != want.kind and not (want.kind == "ref" and _is_refish(a)):
                raise self.err(pc, "argument %s does not fit %s" % (a, d))
        recv = None
        if op in ("invokevirtual", "invokespecial", "invokeinterface"):
            recv = pop()
            if not _is_refish(recv):
                raise self.err(pc, "receiver %s" % (recv,))
        if ir:
            ir.decl = desc
        if op == "invokespecial" and ops[1] == "<init>":
            if recv.kind not in ("uninit", "uninitThis"):
                raise self.err(pc, "<init> on an initialised object %s" % (recv,))
            if recv.kind == "uninit":
                cname = self.ir.new_class[recv.arg]
                if ops[0] != cname:
                    raise self.err(pc, "<init> of %s on new %s" % (ops[0], cname))
                lst = self.ir.new_pairs.setdefault(recv.arg, [])
                if pc not in lst:
                    lst.append(pc)
                kind, newpc = "new", recv.arg
            else:
                cname = self.cls.name
                kind, newpc = ("this" if ops[0] == cname else "super"), None
                if kind == "super" and ops[0] != self.cls.super_name:
                    raise self.err(pc, "super constructor call on %s, superclass is %s" % (ops[0], self.cls.super_name))
            done = ref(cname)
            copies = []
            for i, v in enumerate(stack):
                if v == recv:
                    stack[i] = done
                    copies.append("s%d_r" % i)
            for i, v in enumerate(locs):
                if v == recv:
                    locs[i] = done
                    copies.append("l%d_r" % i)
                    self.ir.var_kinds["l%d_r" % i] = "r"
            if ir:
                ir.new_pc, ir.ctor_kind, ir.constructed = newpc, kind, copies
        elif ret != "V":
            push(desc_vt(ret), ret)
        if recv is not None and not (op == "invokespecial" and ops[1] == "<init>") and recv.kind in ("uninit", "uninitThis"):
            raise self.err(pc, "method call on an uninitialised object")

    # -- driver
    def run(self):
        ins = self.code.instructions
        self._idx = {pc: i for i, (pc, _o, _x) in enumerate(ins)}
        self.build_blocks()
        blocks = self.ir.blocks
        self._by_start = {b.start: b.id for b in blocks}
        entry, work = {0: self.initial()}, [0]
        while work:
            bid = work.pop()
            out = self.run_block(blocks[bid], entry[bid], entry, work, False)
            for s in blocks[bid].succs:
                entry[s], ch = self.merge_state(entry.get(s), out, blocks[bid].end)
                if ch:
                    work.append(s)
        self.ir.params = []
        self.initial()          # re-fill params once (initial() appends)
        for b in blocks:
            if b.id in entry:
                b.reachable = True
                b.entry_locals, b.entry_stack = entry[b.id]
                self.run_block(b, entry[b.id], dict(entry), [], True)
        return self.ir


_CONV = {
    "i2l": (INT, LONG), "i2f": (INT, FLOAT), "i2d": (INT, DOUBLE), "l2i": (LONG, INT), "l2f": (LONG, FLOAT),
    "l2d": (LONG, DOUBLE), "f2i": (FLOAT, INT), "f2l": (FLOAT, LONG), "f2d": (FLOAT, DOUBLE),
    "d2i": (DOUBLE, INT), "d2l": (DOUBLE, LONG), "d2f": (DOUBLE, FLOAT),
    "i2b": (INT, INT), "i2c": (INT, INT), "i2s": (INT, INT)}


def analyze(program, cls, method, coverage=None):
    """Dataflow analysis of one method. `cls` is a ClassInfo or class name, `method` a MethodInfo or
    "name(desc)" string. `coverage` (a Coverage; default none) only feeds the type hierarchy for merges."""
    if isinstance(cls, str):
        cls = program.classes[cls]
    if isinstance(method, str):
        method = next(m for m in cls.methods if m.name + m.desc == method)
    if not method.code:
        raise ConvertError(cls.name, method.name + method.desc, None, "method has no code")
    return _Analyzer(program, coverage or Coverage(), cls, method).run()


def analyze_all(program, coverage=None):
    """Yields (class name, MethodInfo, MethodIR) for every method with code; raises ConvertError."""
    for c in program.classes.values():
        for m in c.methods:
            if m.code:
                yield c.name, m, analyze(program, c, m, coverage)


# ------------------------------------------------------------------ CLI

def _check_jar(path, mc, cov, table):
    prog = load_program(path, mc, table)
    res = resolve(prog, cov)
    return res.missing(), len(prog.classes)


def _plain(a):
    import zipfile
    import jport_emit
    cov = load_coverage()
    prog = load_program(a.jar, a.mc, mp.load(a.mc))
    miss = resolve(prog, cov).missing()
    if miss:
        print("missing:")
        for k in sorted(miss, key=str):
            print("  " + (key_str(k) if len(k) > 2 or k[0] == "class" else " ".join(map(str, k))))
        return 1
    main_cls = a.main
    if not main_cls:
        with zipfile.ZipFile(a.jar) as z:
            mf = z.read("META-INF/MANIFEST.MF").decode()
        main_cls = next(l.split(":", 1)[1].strip() for l in mf.splitlines() if l.startswith("Main-Class:")).replace(".", "/")
    out = a.out or os.path.join("jport-out.nosync", "converted", os.path.basename(a.jar)[:-4])
    os.makedirs(out, exist_ok=True)
    try:
        jport_emit.write_plain(prog, cov, out, main_cls, os.path.join(os.path.dirname(os.path.abspath(__file__)), "rust", "jrt", "src"))
    except ConvertError as e:
        print("unsupported:", e)
        return 1
    print(out)
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(prog="jport_convert")
    ap.add_argument("jar", nargs="?")
    ap.add_argument("--check", metavar="JAR_OR_DIR")
    ap.add_argument("--plain", action="store_true")
    ap.add_argument("--out")
    ap.add_argument("--main")
    ap.add_argument("--mc", default="1.21.11")
    a = ap.parse_args(argv)
    if a.plain:
        return _plain(a)
    if not a.check:
        ap.error("--check JAR_OR_DIR or JAR --plain is required")
    cov = load_coverage()
    table = mp.load(a.mc)
    if table is None:
        print("note: no intermediary/Mojang mappings found for %s: names are used as they are" % a.mc)
    p = os.path.expanduser(a.check)
    jars = sorted(glob.glob(os.path.join(p, "*.jar"))) if os.path.isdir(p) else [p]
    ranked, bad = Counter(), False
    for j in jars:
        name = os.path.basename(j)
        try:
            miss, n = _check_jar(j, a.mc, cov, table)
        except (bc.BytecodeError, OSError, ValueError, KeyError) as e:
            print("%s: ERROR %s" % (name, str(e)[:200]))
            bad = True
            continue
        if not miss:
            print("%s: OK (%d classes)" % (name, n))
            continue
        bad = True
        print("%s: %d missing" % (name, len(miss)))
        shown = sorted(miss, key=lambda m: key_str(m[0]))
        for k, _why in shown[:25 if len(jars) > 1 else None]:
            print("  %s" % key_str(k))
        if len(jars) > 1 and len(shown) > 25:
            print("  ... +%d more" % (len(shown) - 25))
        ranked.update({key_str(k) for k, _ in miss})
    if len(jars) > 1 and ranked:
        print("\nmost-needed missing members (jars needing each):")
        for k, n in ranked.most_common(50):
            print("%4d  %s" % (n, k))
        print("%d distinct missing references in total" % len(ranked))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
