"""Emitting half of `jport convert`: MethodIR -> Rust. Vertical slice: static methods of program classes with
scalar arithmetic, locals, branches, arrays, strings (StringConcatFactory), library static/virtual calls through
coverage. Unsupported ops raise ConvertError naming the instruction."""
import hashlib
import os
import re
import shutil
import struct

import jport_convert as jc

ACC_INTERFACE, ACC_ABSTRACT = 0x200, 0x400
DEFV = {"Z": "false", "B": "0", "C": "0", "S": "0", "I": "0", "J": "0", "F": "0.0", "D": "0.0"}
BOX = {"Z": "jrt::Value::Z(%s)", "B": "jrt::Value::B(%s)", "C": "jrt::Value::C(%s)", "S": "jrt::Value::S(%s)",
       "I": "jrt::Value::I(%s)", "J": "jrt::Value::J(%s)", "F": "jrt::Value::F(%s)", "D": "jrt::Value::D(%s)", "V": "{0}jrt::Value::Void"}
UNBOX = {"Z": "%s.as_bool()?", "B": "(%s.as_i32()? as i8)", "C": "(%s.as_i32()? as u16)", "S": "(%s.as_i32()? as i16)",
         "I": "%s.as_i32()?", "J": "%s.as_i64()?", "F": "%s.as_f32()?", "D": "%s.as_f64()?"}

RT = {"i": "i32", "j": "i64", "f": "f32", "d": "f64", "r": "jrt::Ref"}
DEF = {"i": "0", "j": "0", "f": "0.0", "d": "0.0", "r": "None"}
BIN = {"iadd": "wrapping_add", "isub": "wrapping_sub", "imul": "wrapping_mul", "ladd": "wrapping_add",
       "lsub": "wrapping_sub", "lmul": "wrapping_mul"}
FBIN = {"fadd": "+", "fsub": "-", "fmul": "*", "fdiv": "/", "frem": "%", "dadd": "+", "dsub": "-", "dmul": "*",
        "ddiv": "/", "drem": "%"}
IBIT = {"iand": "&", "ior": "|", "ixor": "^", "land": "&", "lor": "|", "lxor": "^"}
SHIFT = {"ishl", "ishr", "iushr", "lshl", "lshr", "lushr"}
CONV = {"i2l": "{0} as i64", "i2f": "{0} as f32", "i2d": "{0} as f64", "l2i": "{0} as i32", "l2f": "{0} as f32",
        "l2d": "{0} as f64", "f2i": "jrt::math::f2i({0})", "f2l": "jrt::math::f2l({0})", "f2d": "{0} as f64",
        "d2i": "jrt::math::d2i({0})", "d2l": "jrt::math::d2l({0})", "d2f": "{0} as f32",
        "i2b": "{0} as i8 as i32", "i2c": "{0} as u16 as i32", "i2s": "{0} as i16 as i32"}
CMP = {"ifeq": "==", "ifne": "!=", "iflt": "<", "ifge": ">=", "ifgt": ">", "ifle": "<=",
       "if_icmpeq": "==", "if_icmpne": "!=", "if_icmplt": "<", "if_icmpge": ">=", "if_icmpgt": ">", "if_icmple": "<="}
ARR = {"i": ("i32", "{0}"), "b": ("i8", "{0} as i32"), "c": ("u16", "{0} as i32"), "s": ("i16", "{0} as i32"),
       "l": ("i64", "{0}"), "f": ("f32", "{0}"), "d": ("f64", "{0}"), "a": ("jrt::Ref", "{0}")}


VALL = {"Z": "jrt::Value::Z(%s != 0)", "B": "jrt::Value::B(%s as i8)", "C": "jrt::Value::C(%s as u16)",
        "S": "jrt::Value::S(%s as i16)", "I": "jrt::Value::I(%s)", "J": "jrt::Value::J(%s)",
        "F": "jrt::Value::F(%s)", "D": "jrt::Value::D(%s)"}
ADAPT = {"Z": "(jrt::boxed::adapt_bool(%s)? as i32)", "B": "jrt::boxed::adapt_i32(%s)?", "C": "jrt::boxed::adapt_i32(%s)?",
         "S": "jrt::boxed::adapt_i32(%s)?", "I": "jrt::boxed::adapt_i32(%s)?", "J": "jrt::boxed::adapt_i64(%s)?",
         "F": "jrt::boxed::adapt_f32(%s)?", "D": "jrt::boxed::adapt_f64(%s)?"}


def val_of(v, t):
    """A local of descriptor type `t` as a jrt::Value."""
    return VALL.get(t[0], "jrt::Value::R(%s.clone())") % v


class Fake:
    def __init__(self, **kw):
        self.__dict__.update(kw)


def split_desc(d):
    """'(IJLjava/lang/String;[I)V' -> (['I','J','Ljava/lang/String;','[I'], 'V')"""
    i, out = 1, []
    while d[i] != ")":
        j = i
        while d[j] == "[":
            j += 1
        j = d.index(";", j) + 1 if d[j] == "L" else j + 1
        out.append(d[i:j])
        i = j
    return out, d[i + 1:]


def kind_of(desc):
    return {"J": "j", "F": "f", "D": "d"}.get(desc[0], "r" if desc[0] in "L[" else "i")


def rust_ty(desc):
    return {"Z": "bool", "B": "i8", "C": "u16", "S": "i16", "I": "i32", "J": "i64", "F": "f32", "D": "f64",
            "V": "()"}.get(desc[0], "jrt::Ref")


def to_rust(v, desc):
    """Convert an IR variable to a Rust value of descriptor type."""
    return {"Z": "(%s != 0)", "B": "(%s as i8)", "C": "(%s as u16)", "S": "(%s as i16)"}.get(desc[0], "%s") % v \
        if desc[0] in "ZBCS" else (v + ".clone()" if desc[0] in "L[" else v)


def from_rust(e, desc):
    return {"Z": "(%s) as i32", "B": "(%s) as i32", "C": "(%s) as i32", "S": "(%s) as i32"}.get(desc[0], "%s") % e


def mangle(s):
    return re.sub(r"[^A-Za-z0-9]", "_", s)


def mod_name(cls):
    return "c_" + mangle(cls)


def fn_name(m):
    return "m_%s_%s" % (mangle(m.name), hashlib.md5(m.desc.encode()).hexdigest()[:6])


def const_expr(c):
    k, v = c.kind, c.value
    if k == "int":
        return "%di32" % v if v >= 0 else "(%di32)" % v
    if k == "long":
        return "%di64" % v if v >= 0 else "(%di64)" % v
    if k == "float":
        return "f32::from_bits(0x%08x)" % struct.unpack(">I", struct.pack(">f", v))[0]
    if k == "double":
        return "f64::from_bits(0x%016x)" % struct.unpack(">Q", struct.pack(">d", v))[0]
    if k == "String":
        return "jrt::jstr(%s)" % rust_str(v)
    raise ValueError(k)


def rust_str(s):
    return '"' + "".join(c if 32 <= ord(c) < 127 and c not in '"\\' else "\\u{%x}" % ord(c) for c in s) + '"'


class Emitter:
    def __init__(self, program, cov, res=None):
        self.p, self.cov = program, cov
        self.disp = {}
        self.arrays = set()
        self.lams = []

    def err(self, ir, pc, msg):
        return jc.ConvertError(ir.cls.name, ir.name + ir.desc, pc, msg)

    def path_of(self, owner, name, desc):
        ci = self.p.classes[owner]
        m = next(m for m in ci.methods if m.name == name and m.desc == desc)
        return "crate::r#gen::%s::%s" % (mod_name(owner), fn_name(m))

    # ------------------------------------------------------------ one method
    def method(self, ci, m):
        ir = jc.analyze(self.p, ci, m, self.cov)
        ptypes, ret = split_desc(m.desc)
        if not ir.is_static:
            ptypes = ["Ljava/lang/Object;"] + ptypes
        sig = ", ".join("p%d: %s" % (i, rust_ty(d)) for i, d in enumerate(ptypes))
        out = ["pub fn %s(%s) -> Result<%s, jrt::Throw> {" % (fn_name(m), sig, rust_ty(ret))]
        names = {}
        for pc in ir.order:
            ins = ir.insns[pc]
            for v in ins.uses + ins.defs:
                names[v] = v[-1]
        if ir.handlers:
            names["s0_r"] = "r"
        for v, k in sorted(names.items()):
            out.append("    let mut %s: %s = %s;" % (v, RT[k], DEF[k]))
        for i, (v, vt, d) in enumerate(ir.params):
            if v not in names:
                out.append("    let mut %s: %s = %s;" % (v, RT[v[-1]], DEF[v[-1]]))
            out.append("    %s = %s;" % (v, {"Z": "p%d as i32", "B": "p%d as i32", "C": "p%d as i32",
                                          "S": "p%d as i32"}.get(ptypes[i][0], "p%d") % i))
        if ir.is_static and m.name != "<clinit>" and self.needs_init(ci):
            out.append("    %s::clinit()?;" % self.modp(ci.name))
        out.append("    let mut pc: usize = 0;")
        out.append("    loop { match pc {")
        for b in ir.blocks:
            if not b.reachable:
                continue
            out.append("        %d => {" % b.start)
            term = False
            body = []
            for pc in sorted(p for p in ir.order if b.start <= p < b.end):
                ins = ir.insns[pc]
                s, t = self.insn(ir, ins, ptypes, ret)
                body.extend(s)
                term = t
            if not term:
                body.append("pc = %d; continue;" % b.end)
            hs = [h for h in ir.handlers if h[0] <= b.start and b.end <= h[1]]
            if hs:
                body = ["return Ok(Some(%s));" % x[len("return Ok("):-2] if x.startswith("return Ok(") else x.replace("continue;", "return Ok(None);")
                        for x in body]
                out.append("            let r: Result<Option<%s>, jrt::Throw> = (|| {" % rust_ty(ret))
                out.extend("                " + x for x in body)
                out.append("                #[allow(unreachable_code)] Ok(None)")
                out.append("            })();")
                out.append("            match r { Ok(Some(v)) => return Ok(v), Ok(None) => continue, Err(e) => {")
                for _, _, hid, catch in hs:
                    cond = "true" if catch is None else "jrt::instance_of(&e.0, &%s)" % self.cls_path(ir, ir.insns[b.start], catch)
                    out.append("                if %s { s0_r = e.0.clone(); pc = %d; continue; }" % (cond, ir.blocks[hid].start))
                out.append("                return Err(e);")
                out.append("            } }")
            else:
                out.extend("            " + x for x in body)
            out.append("        }")
        out.append('        _ => unreachable!("pc"),')
        out.append("    } }")
        out.append("}")
        return "\n".join(out)

    # ------------------------------------------------------------ one instruction -> (stmts, is_terminator)
    def insn(self, ir, ins, ptypes, ret):
        op, o, u, d = ins.op, ins.operands, ins.uses, ins.defs
        nxt = ir.block_of  # unused
        if op == "nop":
            return [], False
        if op.startswith("iconst") or op.startswith("lconst") or op.startswith("fconst") or op.startswith("dconst"):
            lit = op.split("_")[1].replace("m1", "-1")
            k = d[0][-1]
            return ["%s = %s;" % (d[0], {"i": lit, "j": lit, "f": lit + ".0", "d": lit + ".0"}[k] + {
                "i": "", "j": "", "f": "f32", "d": "f64"}[k])], False
        if op == "aconst_null":
            return ["%s = None;" % d[0]], False
        if op in ("bipush", "sipush"):
            return ["%s = %d;" % (d[0], o[0])], False
        if op in ("ldc", "ldc_w", "ldc2_w"):
            if o[0].kind == "Class":
                return ["%s = jrt::rf(jrt::objects::ClassObj { class: &%s });" % (d[0], self.cls_path(ir, ins, o[0].value))], False
            try:
                return ["%s = %s;" % (d[0], const_expr(o[0]))], False
            except ValueError:
                raise self.err(ir, ins.pc, "ldc %s" % o[0].kind)
        if op in ("iload", "lload", "fload", "dload", "aload", "istore", "lstore", "fstore", "dstore", "astore"):
            return ["%s = %s.clone();" % (d[0], u[0]) if d[0][-1] == "r" else "%s = %s;" % (d[0], u[0])], False
        if ins.moves:
            tmp = ["let t%d = %s.clone();" % (i, s) for i, (_, s) in enumerate(ins.moves)]
            return tmp + ["%s = t%d;" % (dst, i) for i, (dst, _) in enumerate(ins.moves)], False
        if op == "pop" or op == "pop2":
            return [], False
        if op == "iinc":
            return ["%s = %s.wrapping_add(%d);" % (d[0], u[0], o[1])], False
        if op in BIN:
            return ["%s = %s.%s(%s);" % (d[0], u[0], BIN[op], u[1])], False
        if op in FBIN:
            return ["%s = %s %s %s;" % (d[0], u[0], FBIN[op], u[1])], False
        if op in IBIT:
            return ["%s = %s %s %s;" % (d[0], u[0], IBIT[op], u[1])], False
        if op in SHIFT:
            return ["%s = jrt::math::%s(%s, %s);" % (d[0], op, u[0], u[1])], False
        if op in ("idiv", "irem", "ldiv", "lrem"):
            return ["%s = jrt::math::%s(%s, %s)?;" % (d[0], op, u[0], u[1])], False
        if op in ("ineg", "lneg"):
            return ["%s = %s.wrapping_neg();" % (d[0], u[0])], False
        if op in ("fneg", "dneg"):
            return ["%s = -%s;" % (d[0], u[0])], False
        if op in CONV:
            return ["%s = %s;" % (d[0], CONV[op].format(u[0]))], False
        if op in ("lcmp", "fcmpl", "fcmpg", "dcmpl", "dcmpg"):
            return ["%s = jrt::math::%s(%s, %s);" % (d[0], op, u[0], u[1])], False
        if op in ("goto", "goto_w"):
            return ["pc = %d; continue;" % o[0]], True
        if op in CMP:
            rhs = u[1] if len(u) == 2 else "0"
            return ["pc = if %s %s %s { %d } else { %d }; continue;" % (u[0], CMP[op], rhs, o[0], ins.pc + self.size(ir, ins))], True
        if op in ("ifnull", "ifnonnull", "if_acmpeq", "if_acmpne"):
            c = {"ifnull": "%s.is_none()", "ifnonnull": "%s.is_some()",
                 "if_acmpeq": "jrt::ref_eq(&%s, &%%s)", "if_acmpne": "!jrt::ref_eq(&%s, &%%s)"}[op]
            c = c % u[0] if "%%s" not in c else (c.replace("%%s", "%s") % (u[0], u[1]))
            return ["pc = if %s { %d } else { %d }; continue;" % (c, o[0], ins.pc + self.size(ir, ins))], True
        if op in ("ireturn", "lreturn", "freturn", "dreturn", "areturn"):
            return ["return Ok(%s);" % (u[0] + ".clone()" if op == "areturn" else self.ret_conv(u[0], ret))], True
        if op == "return":
            return ["return Ok(());"], True
        if op == "athrow":
            return ["return Err(jrt::Throw(%s.clone()));" % u[0]], True
        if op == "arraylength":
            return ["%s = jrt::array::length(&%s)?;" % (d[0], u[0])], False
        if op == "newarray":
            t = {"boolean": "z", "char": "c", "float": "f", "double": "d", "byte": "b", "short": "s", "int": "i", "long": "j"}[o[0]]
            return ["%s = jrt::array::new_%s(%s)?;" % (d[0], t, u[0])], False
        if op == "anewarray":
            an = "[" + o[0] if o[0][0] == "[" else "[L%s;" % o[0]
            return ["%s = jrt::array::new_ref(&%s, %s)?;" % (d[0], self.cls_path(ir, ins, an), u[0])], False
        if op.endswith("aload") and len(op) == 6:
            ty, cv = ARR[op[0]]
            if op == "baload" and ins.decl == "[Z":
                return ["%s = jrt::array::get::<bool>(&%s, %s)? as i32;" % (d[0], u[0], u[1])], False
            return ["%s = %s;" % (d[0], cv.format("jrt::array::get::<%s>(&%s, %s)?" % (ty, u[0], u[1])))], False
        if op.endswith("astore") and len(op) == 7:
            ty, _ = ARR[op[0]]
            v = u[2]
            if op == "bastore" and ins.decl == "[Z":
                return ["jrt::array::set::<bool>(&%s, %s, %s != 0)?;" % (u[0], u[1], v)], False
            v = {"i32": v, "i8": v + " as i8", "u16": v + " as u16", "i16": v + " as i16"}.get(ty, v)
            return ["jrt::array::set::<%s>(&%s, %s, %s)?;" % (ty, u[0], u[1], v + ".clone()" if ty == "jrt::Ref" else v)], False
        if op in ("getstatic", "putstatic", "getfield", "putfield"):
            return self.field(ir, ins)
        if op == "new":
            return ["%s = None;" % d[0]], False
        if op == "instanceof":
            return ["%s = jrt::instance_of(&%s, &%s) as i32;" % (d[0], u[0], self.cls_path(ir, ins, o[0]))], False
        if op == "checkcast":
            e = "jrt::checkcast(%s.clone(), &%s)?" % (u[0], self.cls_path(ir, ins, o[0]))
            return ["%s = %s;" % (d[0], e) if d else e + ";"], False
        if op == "tableswitch":
            arms = " ".join("%d => %d," % (o[1] + i, t) for i, t in enumerate(o[3]))
            return ["pc = match %s { %s _ => %d }; continue;" % (u[0], arms, o[0])], True
        if op == "lookupswitch":
            arms = " ".join("%d => %d," % (k, t) for k, t in o[1])
            return ["pc = match %s { %s _ => %d }; continue;" % (u[0], arms, o[0])], True
        if op in ("invokestatic", "invokevirtual", "invokeinterface", "invokespecial"):
            return self.invoke(ir, ins)
        if op == "invokedynamic":
            return self.indy(ir, ins)
        raise self.err(ir, ins.pc, "unsupported instruction %s" % op)

    def ret_conv(self, v, ret):
        return {"Z": "%s != 0", "B": "%s as i8", "C": "%s as u16", "S": "%s as i16"}.get(ret[0], "%s") % v

    def size(self, ir, ins):
        """Fallthrough pc: the next instruction in order."""
        i = ir.order.index(ins.pc)
        return ir.order[i + 1] - ins.pc

    def libfield(self, ir, ins):
        owner, name, desc = ins.operands
        row = self.cov.members.get((owner, name, desc))
        if row is None:
            raise self.err(ir, ins.pc, "getstatic %s.%s unresolved" % (owner, name))
        e = row["rust"] + ("()" if row.get("call") or row["rust"].startswith("compat::") or row["rust"].endswith("::out") or row["rust"].endswith("::err") else "")
        return ["%s = %s;" % (ins.defs[0], from_rust(e, desc) if desc[0] in "ZBCS" else e)], False

    # ------------------------------------------------------------ class model helpers
    def modp(self, cn):
        return "crate::r#gen::" + mod_name(cn)

    def lineage(self, ci):
        """ci and its program superclasses, nearest first."""
        out = []
        while ci is not None:
            out.append(ci)
            ci = self.p.classes.get(ci.super_name) if ci.super_name else None
        return out

    def all_ifaces(self, ci):
        seen = []
        def add(n):
            if n in seen:
                return
            seen.append(n)
            if n in self.p.classes:
                for i in self.p.classes[n].interfaces:
                    add(i)
        for c in self.lineage(ci):
            for i in c.interfaces:
                add(i)
        return seen

    def needs_init(self, ci):
        return any(m.name == "<clinit>" for c in self.lineage(ci) for m in c.methods)

    def find_m(self, ci, name, desc):
        return next((m for m in ci.methods if m.name == name and m.desc == desc and m.code is not None
                     and not m.access & jc.ACC_STATIC), None)

    def resolve(self, cn, name, desc):
        """Implementation chosen for a runtime class `cn`: (class, method) or None."""
        ci = self.p.classes[cn]
        for c in self.lineage(ci):
            m = self.find_m(c, name, desc)
            if m:
                return c, m
        for i in self.all_ifaces(ci):
            if i in self.p.classes:
                m = self.find_m(self.p.classes[i], name, desc)
                if m:
                    return self.p.classes[i], m
        return None

    def impl_path(self, c, m):
        return "%s::%s" % (self.modp(c.name), fn_name(m))

    def concrete_subs(self, cn):
        return [k for k, c in sorted(self.p.classes.items()) if not c.access & (ACC_INTERFACE | ACC_ABSTRACT)
                and (k == cn or cn in [x.name for x in self.lineage(c)] or cn in self.all_ifaces(c))]

    def cls_path(self, ir, ins, n):
        if n in self.p.classes:
            return "%s::CLASS" % self.modp(n)
        row = self.cov.classes.get(n)
        if row is None and n.startswith("["):
            self.arrays.add(n)
            return "crate::r#gen::arrays::A_" + mangle(n)
        if row is None:
            raise self.err(ir, ins.pc, "class %s has no runtime Class" % n)
        return row["rust"]

    def decl_field(self, owner, name, desc, static):
        for c in self.lineage(self.p.classes[owner]) if owner in self.p.classes else []:
            if any(f.name == name and f.desc == desc for f in c.fields):
                return c
        for i in self.all_ifaces(self.p.classes[owner]) if owner in self.p.classes else []:
            if i in self.p.classes and any(f.name == name for f in self.p.classes[i].fields):
                return self.p.classes[i]
        return None

    def field(self, ir, ins):
        owner, name, desc = ins.operands
        op, u, d = ins.op, ins.uses, ins.defs
        dc = self.decl_field(owner, name, desc, op.endswith("static"))
        if dc is None:
            if op == "getstatic":
                return self.libfield(ir, ins)
            raise self.err(ir, ins.pc, "%s %s.%s unresolved" % (op, owner, name))
        mp = self.modp(dc.name)
        ini = ["%s::clinit()?;" % mp] if op.endswith("static") and self.needs_init(dc) else []
        if op == "getstatic":
            return ini + ["%s = %s;" % (d[0], from_rust("%s::S_%s.get()" % (mp, mangle(name)), desc))], False
        if op == "putstatic":
            return ini + ["%s::S_%s.set(%s);" % (mp, mangle(name), to_rust(u[0], desc))], False
        if op == "getfield":
            return ["%s = %s;" % (d[0], from_rust("%s::as_this(&%s)?.f_%s.get()" % (mp, u[0], mangle(name)), desc))], False
        return ["%s::as_this(&%s)?.f_%s.set(%s);" % (mp, u[0], mangle(name), to_rust(u[1], desc))], False

    def lib_row(self, owner, name, desc):
        """Coverage row for a call on a program-typed receiver that no program class implements."""
        o = owner
        while o:
            row = self.cov.members.get((o, name, desc))
            if row:
                return row
            o = self.p.classes[o].super_name if o in self.p.classes else None
        return self.cov.members.get(("java/lang/Object", name, desc))

    def dispatcher(self, ir, ins, owner, name, desc):
        key = (owner, name, desc)
        fn = "d_%s_%s_%s" % (mangle(owner), mangle(name), hashlib.md5(desc.encode()).hexdigest()[:6])
        if key not in self.disp:
            pt, ret = split_desc(desc)
            params = ", ".join("a%d: %s" % (i, rust_ty(t)) for i, t in enumerate(pt))
            fwd = ", ".join(("a%d.clone()" if t[0] in "L[" else "a%d") % i for i, t in enumerate(pt))
            out = ["pub fn %s(this: &jrt::Ref, %s) -> Result<%s, jrt::Throw> {" % (fn, params, rust_ty(ret)),
                   "    let c = this.as_ref().ok_or_else(jrt::npe)?.class();"]
            seen = set()
            for k in self.concrete_subs(owner):
                r = self.resolve(k, name, desc)
                if r:
                    out.append("    if std::ptr::eq(c, &%s::CLASS) { return %s(this.clone()%s); }" % (
                        self.modp(k), self.impl_path(*r), ", " + fwd if fwd else ""))
            row = self.lib_row(owner, name, desc)
            if row:
                largs = ["this"] + [("&a%d" if t[0] in "L[" else "a%d") % i for i, t in enumerate(pt)]
                out.append("    %s(%s)" % (row["rust"], ", ".join(largs)))
            else:
                vals = ", ".join(BOX[t[0]] % ("a%d" % i) if t[0] not in "L[" else "jrt::Value::R(a%d.clone())" % i
                                 for i, t in enumerate(pt))
                conv = {"V": ".map(|_| ())", "Z": ".and_then(|v| v.as_bool())", "I": ".and_then(|v| v.as_i32())",
                        "J": ".and_then(|v| v.as_i64())", "F": ".and_then(|v| v.as_f32())",
                        "D": ".and_then(|v| v.as_f64())", "B": ".and_then(|v| v.as_i32().map(|x| x as i8))",
                        "C": ".and_then(|v| v.as_i32().map(|x| x as u16))",
                        "S": ".and_then(|v| v.as_i32().map(|x| x as i16))"}.get(ret[0], ".and_then(|v| v.as_ref())")
                out.append("    this.as_ref().ok_or_else(jrt::npe)?.call(%s, vec![%s])%s" % (
                    rust_str(owner + "." + name + desc), vals, conv))
            out.append("}")
            self.disp[key] = (fn, "\n".join(out))
        return "dispatch::" + fn

    def invoke(self, ir, ins):
        owner, name, desc = ins.operands[:3]
        pt, ret = split_desc(desc)
        u = ins.uses
        op = ins.op
        static = op == "invokestatic"
        args = u if static else u[1:]
        prog = self.p.is_program(owner)
        if owner[0] == "[" and name == "clone":
            return ["%s = jrt::array::clone_ref(&%s)?;" % (ins.defs[0], u[0])], False
        if op == "invokespecial" and name == "<init>":
            return self.ctor(ir, ins, owner, desc, pt, args)
        if prog and (static or op == "invokespecial"):
            if static:
                m = next((m for m in self.p.classes[owner].methods if m.name == name and m.desc == desc), None)
                call = "%s(%s)" % (self.path_of(owner, name, desc), ", ".join(to_rust(a, t) for a, t in zip(args, pt)))
            else:
                r = self.resolve(owner, name, desc)
                if not r:
                    raise self.err(ir, ins.pc, "invokespecial %s.%s%s unresolved" % (owner, name, desc))
                call = "%s(%s)" % (self.impl_path(*r), ", ".join([u[0] + ".clone()"] + [to_rust(a, t) for a, t in zip(args, pt)]))
        elif prog:
            call = "%s(%s)" % (self.dispatcher(ir, ins, owner, name, desc),
                               ", ".join(["&" + u[0]] + [to_rust(a, t) for a, t in zip(args, pt)]))
        else:
            row = self.cov.members.get((owner, name, desc))
            o = owner
            while row is None and o in self.cov.classes and self.cov.classes[o]["super"]:
                o = self.cov.classes[o]["super"]
                row = self.cov.members.get((o, name, desc))
            if row is None:
                raise self.err(ir, ins.pc, "missing %s.%s%s" % (owner, name, desc))
            conv = [("&" + a) if t[0] in "L[" else to_rust(a, t) for a, t in zip(args, pt)]
            if not static:
                conv = ["&" + u[0]] + conv
            call = "%s(%s)" % (row["rust"], ", ".join(conv))
        if ret == "V":
            return ["%s?;" % call], False
        return ["%s = %s;" % (ins.defs[0], from_rust("%s?" % call, ret))], False

    def ctor(self, ir, ins, owner, desc, pt, args):
        u = ins.uses
        conv = [to_rust(a, t) for a, t in zip(args, pt)]
        if ins.ctor_kind == "new":
            if self.p.is_program(owner):
                call = "%s::new_%s(%s)" % (self.modp(owner), hashlib.md5(desc.encode()).hexdigest()[:6], ", ".join(conv))
            else:
                row = self.cov.members.get((owner, "<init>", desc))
                if row is None:
                    raise self.err(ir, ins.pc, "missing constructor %s%s" % (owner, desc))
                call = "%s(%s)" % (row["rust"], ", ".join((a + ".clone()") if t[0] in "L[" else to_rust(a, t) for a, t in zip(args, pt)))
            out = ["%s = %s?;" % (ins.constructed[0], call)]
            return out + ["%s = %s.clone();" % (v, ins.constructed[0]) for v in ins.constructed[1:]], False
        if self.p.is_program(owner):
            m = next(m for m in self.p.classes[owner].methods if m.name == "<init>" and m.desc == desc)
            return ["%s(%s)?;" % (self.impl_path(self.p.classes[owner], m), ", ".join([u[0] + ".clone()"] + conv))], False
        if owner == "java/lang/Object":
            return [], False
        if owner == "java/lang/Enum" and desc == "(Ljava/lang/String;I)V":
            root, _ = self.enum_root(ir.cls)
            return ["%s::as_this(&%s)?.eb.set(jrt::enums::enum_init(%s.clone(), %s, &%s::CLASS)).ok();" % (
                self.modp(root.name), u[0], args[0], args[1], self.modp(root.name))], False
        raise self.err(ir, ins.pc, "super constructor of library class %s not supported" % owner)

    def enum_root(self, ci):
        """The program class directly under java/lang/Enum above `ci` (or ci itself), with ci's .base hops to it."""
        hops = 0
        c = ci
        while c is not None:
            if c.super_name == "java/lang/Enum":
                return c, hops
            c = self.p.classes.get(c.super_name)
            hops += 1
        return None, 0

    def lambda_site(self, ir, ins, bm):
        n = len(self.lams)
        samname, indy_desc = ins.operands[1], ins.operands[2]
        cpt, iret = split_desc(indy_desc)
        iface = iret[1:-1]
        sam_desc, h = bm.args[0].value, bm.args[1].value
        spt, sret = split_desc(sam_desc)
        htp, hret = split_desc(h.desc)
        tparams = (["L%s;" % h.owner] if h.kind in (5, 7, 9) else []) + htp
        if len(tparams) != len(cpt) + len(spt):
            raise self.err(ir, ins.pc, "lambda arity mismatch for %s.%s" % (h.owner, h.name))
        if h.kind == 8:
            hret = "L%s;" % h.owner
        loc = ["l%d_%s" % (i, kind_of(t)) for i, t in enumerate(tparams)]
        body = ["        if method != %s || args.len() != %d { return Err(jrt::abstract_method(method)); }" % (
                    rust_str(iface + "." + samname + sam_desc), len(spt)),
                "        let all: Vec<jrt::Value> = self.caps.iter().cloned().chain(args).collect();"]
        for i, t in enumerate(tparams):
            body.append("        let mut %s: %s = %s;" % (loc[i], RT[loc[i][-1]], ADAPT.get(t[0], "jrt::boxed::adapt_ref(%s)?") % ("all[%d].clone()" % i)))
        dv_ = "d0_" + kind_of(hret) if hret != "V" else None
        if dv_:
            body.append("        let mut %s: %s = %s;" % (dv_, RT[dv_[-1]], DEF[dv_[-1]]))
        op = {6: "invokestatic", 7: "invokespecial", 8: "invokespecial"}.get(h.kind, "invokevirtual")
        if h.kind == 8:
            body.append("        let u0_r: jrt::Ref = None;")
            fake = Fake(op=op, operands=(h.owner, "<init>", h.desc), uses=["u0_r"] + loc, defs=[], pc=ins.pc,
                        ctor_kind="new", constructed=[dv_])
        else:
            fake = Fake(op=op, operands=(h.owner, h.name, h.desc), uses=loc, defs=[dv_] if dv_ else [], pc=ins.pc)
        lines, _ = self.invoke(ir, fake)
        body += ["        " + l for l in lines]
        if hret == "V" or sret == "V":
            ret = "jrt::Value::Void"
        else:
            ret = val_of(dv_, hret)
            if sret[0] in "L[" and hret[0] not in "L[":
                ret = "jrt::Value::R(jrt::boxed::adapt_ref(%s)?)" % ret
            elif sret[0] not in "L[" and hret[0] in "L[":
                ret = {"Z": "jrt::Value::Z(jrt::boxed::adapt_bool(%s)?)", "J": "jrt::Value::J(jrt::boxed::adapt_i64(%s)?)",
                       "F": "jrt::Value::F(jrt::boxed::adapt_f32(%s)?)", "D": "jrt::Value::D(jrt::boxed::adapt_f64(%s)?)"}.get(
                    sret[0], "jrt::Value::I(jrt::boxed::adapt_i32(%s)?)") % ret
        body.append("        Ok(%s)" % ret)
        try:
            ifs = "&[&%s]" % self.cls_path(ir, ins, iface)
        except jc.ConvertError:
            ifs = "&[]"
        self.lams.append("\n".join([
            "pub struct L%d { pub caps: Vec<jrt::Value> }" % n,
            "pub static L%d_CLASS: jrt::Class = jrt::Class { name: %s, super_class: Some(&jrt::object::OBJECT), interfaces: %s };" % (
                n, rust_str("%s$$Lambda$%d" % (ir.cls.name, n)), ifs),
            "impl jrt::Object for L%d {" % n,
            "    fn class(&self) -> &'static jrt::Class { &L%d_CLASS }" % n,
            "    fn as_any(&self) -> &dyn std::any::Any { self }",
            "    fn call(&self, method: &str, args: Vec<jrt::Value>) -> Result<jrt::Value, jrt::Throw> {"] + body + ["    }", "}"]))
        return ["%s = jrt::rf(crate::r#gen::lambdas::L%d { caps: vec![%s] });" % (
            ins.defs[0], n, ", ".join(val_of(u, t) for u, t in zip(ins.uses, cpt)))], False

    def indy(self, ir, ins):
        ci = ir.cls
        bm = ci.bootstrap_methods[ins.operands[0]]
        if bm.handle.name in ("metafactory", "altMetafactory"):
            return self.lambda_site(ir, ins, bm)
        if bm.handle.name != "makeConcatWithConstants":
            raise self.err(ir, ins.pc, "unsupported bootstrap %s" % bm.handle.name)
        recipe = bm.args[0].value
        consts = [a.value for a in bm.args[1:]]
        rec = "".join(("\x01" if ch == "\x01" else str(consts.pop(0)) if ch == "\x02" else ch) for ch in recipe)
        pt, _ = split_desc(ins.operands[2])
        vals = [val_of(a, t) for a, t in zip(ins.uses, pt)]
        return ["%s = jrt::string::concat(%s, &[%s])?;" % (ins.defs[0], rust_str(rec), ", ".join(vals))], False


def dv(desc):
    return DEFV.get(desc[0], "None")


def emit_class(em, ci, errors=None):
    """One module for one program class: CLASS, clinit, statics, struct, ctors, methods, Object impl."""
    mp = em.modp
    isif = bool(ci.access & ACC_INTERFACE)
    conc = not ci.access & (ACC_INTERFACE | ACC_ABSTRACT)
    sup = ci.super_name
    sup_prog = sup in em.p.classes
    if sup_prog:
        sup_cls = "&%s::CLASS" % mp(sup)
    else:
        row = em.cov.classes.get(sup) if sup else None
        sup_cls = "&" + (row["rust"] if row else "jrt::object::OBJECT")
    ifs = []
    for i in ci.interfaces:
        if i in em.p.classes:
            ifs.append("&%s::CLASS" % mp(i))
        elif i in em.cov.classes:
            ifs.append("&" + em.cov.classes[i]["rust"])
    out = ["#![allow(unused_mut, unused_variables, unreachable_code, unused_assignments, non_snake_case, dead_code, unused_imports)]",
           "use crate::jrt;", "use crate::r#gen::dispatch;"] + (["use crate::compat;"] if em.compat else []) + ["",
           "pub static CLASS: jrt::Class = jrt::Class { name: %s, super_class: Some(%s), interfaces: &[%s] };" % (
               rust_str(ci.name), sup_cls, ", ".join(ifs)),
           'pub static INIT: jrt::ClassInit = jrt::ClassInit::new(%s);' % rust_str(ci.name)]
    clm = next((m for m in ci.methods if m.name == "<clinit>" and m.code is not None), None)
    body = ""
    if sup_prog:
        body += "%s::clinit()?; " % mp(sup)
    if clm:
        body += "%s()?; " % fn_name(clm)
    if sup == "java/lang/Enum":
        consts = ["S_%s.get()" % mangle(f.name) for f in ci.fields if f.access & 0x4000]
        body += "jrt::enums::register_enum(&CLASS, vec![%s]); " % ", ".join(consts)
    out.append("pub fn clinit() -> Result<(), jrt::Throw> { INIT.ensure(|| { %sOk(()) }) }" % body)
    for f in ci.fields:
        if f.access & jc.ACC_STATIC:
            out.append("pub static S_%s: jrt::Static<%s> = jrt::Static::new(%s);" % (mangle(f.name), rust_ty(f.desc), dv(f.desc)))
    if not isif:
        out.append("pub struct T {")
        out.append("    pub me: jrt::Field<Option<std::sync::Weak<dyn jrt::Object>>>,")
        if sup_prog:
            out.append("    pub base: %s::T," % mp(sup))
        iseroot = sup == "java/lang/Enum"
        if iseroot:
            out.append("    pub eb: std::sync::OnceLock<jrt::enums::EnumBase>,")
        for f in ci.fields:
            if not f.access & jc.ACC_STATIC:
                out.append("    pub f_%s: jrt::Field<%s>," % (mangle(f.name), rust_ty(f.desc)))
        out.append("}")
        out.append("pub fn alloc() -> T { T { me: jrt::Field::new(None),%s%s %s } }" % (
            " base: %s::alloc()," % mp(sup) if sup_prog else "",
            " eb: Default::default()," if iseroot else "",
            " ".join("f_%s: jrt::Field::new(%s)," % (mangle(f.name), dv(f.desc)) for f in ci.fields if not f.access & jc.ACC_STATIC)))
        out.append("pub fn as_this(r: &jrt::Ref) -> Result<&T, jrt::Throw> {")
        out.append("    let a = r.as_ref().ok_or_else(jrt::npe)?;")
        out.append("    let an = a.as_any();")
        out.append("    if let Some(x) = an.downcast_ref::<T>() { return Ok(x); }")
        for k, c in sorted(em.p.classes.items()):
            if k != ci.name and not c.access & (ACC_INTERFACE | ACC_ABSTRACT):
                chain = [x.name for x in em.lineage(c)]
                if ci.name in chain:
                    out.append("    if let Some(x) = an.downcast_ref::<%s::T>() { return Ok(&x%s); }" % (
                        mp(k), ".base" * chain.index(ci.name)))
        out.append('    Err(jrt::class_cast(&format!("class {} cannot be cast to class %s", a.class().java_name())))' % ci.name.replace("/", "."))
        out.append("}")
    for m in ci.methods:
        if m.code is None:
            continue
        try:
            out.append(em.method(ci, m))
        except jc.ConvertError as e:
            if errors is None:
                raise
            errors.append(e)
            pt, ret = split_desc(m.desc)
            ps = (["Ljava/lang/Object;"] if not m.access & jc.ACC_STATIC else []) + pt
            out.append("pub fn %s(%s) -> Result<%s, jrt::Throw> { Err(jrt::abstract_method(%s)) }" % (
                fn_name(m), ", ".join("_p%d: %s" % (i, rust_ty(d)) for i, d in enumerate(ps)), rust_ty(ret),
                rust_str("unconverted: " + ci.name + "." + m.name + m.desc)))
        out.append("")
    if conc:
        for m in ci.methods:
            if m.name != "<init>" or m.code is None:
                continue
            pt, _ = split_desc(m.desc)
            h = hashlib.md5(m.desc.encode()).hexdigest()[:6]
            ps = ", ".join("a%d: %s" % (i, rust_ty(d)) for i, d in enumerate(pt))
            fw = "".join(", a%d" % i for i in range(len(pt)))
            out.append("pub fn new_%s(%s) -> Result<jrt::Ref, jrt::Throw> {" % (h, ps))
            out.append("    clinit()?;")
            out.append("    let a = std::sync::Arc::new(alloc());")
            out.append("    let d: std::sync::Arc<dyn jrt::Object> = a.clone();")
            out.append("    a.me.set(Some(std::sync::Arc::downgrade(&d)));")
            out.append("    let r: jrt::Ref = Some(d);")
            out.append("    %s(r.clone()%s)?;" % (fn_name(m), fw))
            out.append("    Ok(r)")
            out.append("}")
        out.extend(object_impl(em, ci))
    return "\n".join(out) + "\n"


def lib_supers(em, ci):
    """Library classes/interfaces above a program class (through coverage rows)."""
    seen, todo = [], [x for x in em.all_ifaces(ci) + [c.super_name for c in em.lineage(ci)] if x]
    while todo:
        n = todo.pop()
        if n in seen:
            continue
        seen.append(n)
        if n in em.p.classes:
            todo += [x for x in em.p.classes[n].interfaces + ([em.p.classes[n].super_name] if em.p.classes[n].super_name else [])]
        elif n in em.cov.classes:
            todo += em.cov.classes[n]["interfaces"] + ([em.cov.classes[n]["super"]] if em.cov.classes[n]["super"] else [])
    return [n for n in seen if n not in em.p.classes and n != "java/lang/Object"]


def object_impl(em, ci):
    cn = ci.name
    out = ["impl jrt::Object for T {",
           "    fn class(&self) -> &'static jrt::Class { &CLASS }",
           "    fn as_any(&self) -> &dyn std::any::Any { self }"]
    libs = set(lib_supers(em, ci))
    root, hops = em.enum_root(ci)
    if root:
        out.append("    fn enum_base(&self) -> Option<&jrt::enums::EnumBase> { self.%seb.get() }" % ("base." * hops))
    arms = []
    for (o, n, d), row in sorted(em.cov.members.items()):
        if o not in libs or row.get("kind") != "virtual" or n == "<init>":
            continue
        r = em.resolve(cn, n, d)
        if not r:
            continue
        pt, ret = split_desc(d)
        args = []
        for i, t in enumerate(pt):
            a = "args[%d]" % (i)
            args.append(a + ".as_ref()?" if t[0] in "L[" else UNBOX[t[0]] % a)
        call = "%s(this.clone()%s)?" % (em.impl_path(*r), "".join(", " + a for a in args))
        if ret == "V":
            val = "{ %s; Ok(jrt::Value::Void) }" % call
        else:
            val = "{ let v = %s; Ok(%s) }" % (call, "jrt::Value::R(v)" if ret[0] in "L[" else BOX[ret[0]] % "v")
        arms.append("            %s => %s," % (rust_str(o + "." + n + d), val))
    if arms:
        out.append("    fn call(&self, key: &str, args: Vec<jrt::Value>) -> Result<jrt::Value, jrt::Throw> {")
        out.append("        let this: jrt::Ref = self.me.get().and_then(|w| w.upgrade());")
        out.append("        match key {")
        out.extend(arms)
        out.append("            _ => Err(jrt::abstract_method(key)),")
        out.append("        }")
        out.append("    }")
    for name, desc, sig, call in (("toString", "()Ljava/lang/String;", "fn java_to_string(&self) -> Result<jrt::Ref, jrt::Throw>", "(this)"),
                                  ("equals", "(Ljava/lang/Object;)Z", "fn java_equals(&self, other: &jrt::Ref) -> Result<bool, jrt::Throw>", "(this, other.clone())"),
                                  ("hashCode", "()I", "fn java_hash_code(&self) -> Result<i32, jrt::Throw>", "(this)")):
        r = em.resolve(cn, name, desc)
        if r:
            out.append("    %s {" % sig)
            out.append("        let this: jrt::Ref = self.me.get().and_then(|w| w.upgrade());")
            out.append("        %s%s" % (em.impl_path(*r), call))
            out.append("    }")
    out.append("}")
    return out


def emit_program(program, cov, src_dir, entrypoints, errors=None):
    """Write gen/mod.rs, gen/dispatch.rs and one module per class under `src_dir` (the crate's src/gen).
    entrypoints: [(class, method, desc)] run in order by `gen::entrypoints()`. With `errors` (a list), methods that
    fail to convert become stubs and their ConvertErrors are appended instead of raised."""
    em = Emitter(program, cov)
    em.compat = os.path.isdir(os.path.join(os.path.dirname(os.path.normpath(src_dir)), "compat"))
    os.makedirs(src_dir, exist_ok=True)
    mods = []
    for name, ci in sorted(program.classes.items()):
        mods.append(mod_name(name))
        text = emit_class(em, ci, errors)
        with open(os.path.join(src_dir, mod_name(name) + ".rs"), "w") as f:
            f.write(text)
    with open(os.path.join(src_dir, "arrays.rs"), "w") as f:
        f.write("#![allow(non_upper_case_globals, dead_code)]\nuse crate::jrt;\n\n" + "".join(
            "pub static A_%s: jrt::Class = jrt::Class { name: %s, super_class: Some(&jrt::object::OBJECT), interfaces: &[] };\n" % (
                mangle(n), rust_str(n)) for n in sorted(em.arrays)))
    with open(os.path.join(src_dir, "lambdas.rs"), "w") as f:
        f.write("#![allow(unused_variables, unused_mut, dead_code, unused_imports, non_snake_case, non_upper_case_globals)]\n"
                "use super::dispatch;\nuse crate::jrt;\n" + ("use crate::compat;\n" if em.compat else "") + "\n" + "\n\n".join(em.lams) + "\n")
    with open(os.path.join(src_dir, "dispatch.rs"), "w") as f:
        f.write("#![allow(unused_variables, dead_code, unused_imports, non_snake_case)]\nuse crate::jrt;\n"
                + ("use crate::compat;\n" if em.compat else "") + "\n"
                + "\n\n".join(b for _, b in (em.disp[k] for k in sorted(em.disp))) + "\n")
    calls = []
    for ep in entrypoints:
        cn, mn = ep[0], ep[1]
        ci = program.classes[cn]
        m = next(m for m in ci.methods if m.name == mn and (len(ep) < 3 or m.desc == ep[2]))
        desc = m.desc
        pt, _ = split_desc(desc)
        if pt not in ([], ["[Ljava/lang/String;"]):
            raise jc.ConvertError(cn, mn + desc, 0, "entrypoint parameters not supported")
        arg = ["args.clone()"] if pt else []
        if m.access & jc.ACC_STATIC:
            calls.append("    %s::%s(%s)?;" % (mod_name(cn), fn_name(m), ", ".join(arg)))
        else:
            ctor = next(c for c in ci.methods if c.name == "<init>" and c.desc == "()V")
            calls.append("    let o = %s::new_%s()?;" % (mod_name(cn), hashlib.md5(b"()V").hexdigest()[:6]))
            calls.append("    %s::%s(%s)?;" % (mod_name(cn), fn_name(m), ", ".join(["o.clone()"] + arg)))
    with open(os.path.join(src_dir, "mod.rs"), "w") as f:
        # Java names and the pc state machines' unused stores and dead arms are expected in generated code.
        f.write("#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, unused, unreachable_code,"
                " unreachable_patterns)]\n"
                "pub mod dispatch;\npub mod arrays;\npub mod lambdas;\n" + "".join("pub mod %s;\n" % m for m in mods)
                + "\npub fn entrypoints() -> Result<(), crate::jrt::Throw> {\n"
                + "    let args = crate::jrt::array::new_ref(&crate::jrt::OBJECT, 0)?;\n"
                + "\n".join(calls) + "\n    Ok(())\n}\n")


def write_plain(program, cov, out_dir, main_class, jrt_src):
    src = os.path.join(out_dir, "src")
    os.makedirs(os.path.join(src, "gen"), exist_ok=True)
    shutil.rmtree(os.path.join(src, "jrt"), ignore_errors=True)
    shutil.copytree(jrt_src, os.path.join(src, "jrt"))
    emit_program(program, cov, os.path.join(src, "gen"), [(main_class, "main", "([Ljava/lang/String;)V")])
    with open(os.path.join(src, "main.rs"), "w") as f:
        f.write("""#![allow(dead_code, unused_imports)]
mod jrt;
mod r#gen;
fn main() {
    jrt::system::use_real_stdout();
    if let Err(e) = r#gen::entrypoints() {
        let s = jrt::obj_to_string(&e.0).ok().and_then(|r| jrt::string::display(&r).ok()).unwrap_or_default();
        eprintln!("Exception in thread \\"main\\" {s}");
        std::process::exit(1);
    }
}
""")
    pkg = mangle(os.path.basename(out_dir.rstrip("/")))
    with open(os.path.join(out_dir, "Cargo.toml"), "w") as f:
        f.write('[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2024"\n\n[workspace]\n' % pkg)
