"""jport plan and verify on hand-made inputs (no jars, no Horizon build needed).

python3 -m unittest discover -s tools/jport/tests
"""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import jport_plan  # noqa: E402
import jport_port  # noqa: E402
import jport_verify  # noqa: E402

MAPS = {
    "fabric": {"net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents": [
        {"fabric": "net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents#END_SERVER_TICK",
         "hooks": ["server_tick_post"], "confidence": "exact"}]},
    "targets": {"net.minecraft.client.gui.Gui": [
        {"class": "net.minecraft.client.gui.Gui", "methods": ["render"], "hooks": [],
         "rust_targets": ["horizon_client::hud::draw_hud"], "confidence": "partial"}]},
    "builtin": {"sodium": {"status": "builtin", "by": "Horizon's renderer"}},
}
CATALOG = {"server_tick_post": {"name": "server_tick_post",
                                "api": {"method": "server_tick_post", "event": "ServerTickPostEvent"}}}


def analysis(**kw):
    a = {"jar": "x.jar", "loader": "fabric", "mod": {"id": "demo-mod", "name": "Demo", "version": "1.0",
                                                     "license": ["MIT"]},
         "fabric_api": [], "mixins": [], "features": {}, "assets": {"counts": {}}, "data": {"counts": {}}}
    a.update(kw)
    return a


class PlanTest(unittest.TestCase):
    def test_builtin_short_circuits(self):
        p = jport_plan.plan(analysis(mod={"id": "sodium", "license": ["PolyForm-Shield"]}), MAPS, CATALOG)
        self.assertEqual(p["status"], "builtin")

    def test_mapped_event_is_auto(self):
        p = jport_plan.plan(analysis(fabric_api=["net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents"]),
                            MAPS, CATALOG)
        self.assertEqual((p["status"], p["score"]), ("auto", 1.0))
        self.assertEqual(p["features"][0]["hooks"], ["server_tick_post"])

    def test_only_used_members_are_judged(self):
        cls = "net.fabricmc.fabric.api.client.screen.v1.ScreenEvents"
        maps = dict(MAPS, fabric={cls: [
            {"fabric": cls + "#AFTER_INIT", "hooks": ["server_tick_post"], "confidence": "exact"},
            {"fabric": cls + "#beforeRender", "hooks": [], "confidence": "missing", "status": "missing", "note": "x"}]})
        used = analysis(fabric_api=[cls], fabric_api_members=[cls + "#AFTER_INIT"])
        self.assertEqual(jport_plan.plan(used, maps, CATALOG)["status"], "auto")
        both = analysis(fabric_api=[cls], fabric_api_members=[cls + "#AFTER_INIT", cls + "#beforeRender"])
        self.assertNotEqual(jport_plan.plan(both, maps, CATALOG)["status"], "auto")
        unknown = analysis(fabric_api=[cls], fabric_api_members=[cls + "#AFTER_INIT", cls + "#afterNewThing"])
        f = jport_plan.plan(unknown, maps, CATALOG)["features"][0]
        self.assertNotEqual(f["status"], "mapped")
        self.assertIn("afterNewThing", f["note"])

    def test_unmapped_mixin_is_a_blocker(self):
        mx = [{"targets": ["net.minecraft.world.entity.Entity"],
               "injectors": [{"kind": "Inject", "method": ["tick"], "at": [{"value": "HEAD"}]}]}]
        p = jport_plan.plan(analysis(mixins=mx), MAPS, CATALOG)
        self.assertEqual(p["status"], "hard")
        self.assertEqual(len(p["blockers"]), 1)

    def test_mixin_with_rust_target_is_partial(self):
        mx = [{"targets": ["net.minecraft.client.gui.Gui"],
               "injectors": [{"kind": "Inject", "method": ["render"], "at": [{"value": "TAIL"}]}]}]
        f = jport_plan.plan(analysis(mixins=mx), MAPS, CATALOG)["features"][0]
        self.assertEqual((f["status"], f["injection_kind"]), ("partial", "RETURN"))

    def test_mid_method_inject_is_not_a_head_injection(self):
        mx = [{"targets": ["net.minecraft.client.gui.Gui"],
               "injectors": [{"kind": "Inject", "method": ["render"], "at": [{"value": "INVOKE"}]},
                             {"kind": "Redirect", "method": ["render"], "at": [{"value": "INVOKE"}]}]}]
        plan = jport_plan.plan(analysis(mixins=mx), MAPS, CATALOG)
        self.assertEqual([f["injection_kind"] for f in plan["features"]], ["AT_INVOKE", "REPLACE"])

    def test_content_only(self):
        p = jport_plan.plan(analysis(assets={"counts": {"textures": 3}}), MAPS, CATALOG)
        self.assertEqual(p["status"], "content-only")

    def test_licence_policy(self):
        self.assertTrue(jport_plan.licence_policy(["MIT"])["source_assisted"])
        self.assertFalse(jport_plan.licence_policy(["CC-BY-NC-SA-4.0"])["publishable"])
        self.assertFalse(jport_plan.licence_policy(["All Rights Reserved"])["source_assisted"])
        self.assertFalse(jport_plan.licence_policy([])["source_assisted"])


class VerifyTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.port = Path(self.tmp.name)
        b = self.port / "bundle"
        (b / "src").mkdir(parents=True)
        (b / "horizon-mod.toml").write_text(
            'id = "demo_mod"\nname = "Demo"\nversion = "1.0"\napi = "0.2"\nside = "both"\ncapabilities = ["registries"]\n\n[native]\ngame = "26.3"\n'
            f'horizon = "{jport_verify.HORIZON_COMMIT}"\nmixins = "{jport_verify.MIXINS_COMMIT}"\n')
        (b / "Cargo.toml").write_text('[package]\nname = "mod-demo-mod"\nversion = "1.0"\nedition = "2024"\n\n'
                                      f'[dependencies]\n{jport_verify.API_DEP}\n')

    def tearDown(self):
        self.tmp.cleanup()

    def lib(self, body):
        (self.port / "bundle/src/lib.rs").write_text(
            "use mod_api::*;\n#[derive(Default)]\nstruct Mod;\n\n#[mod_api::horizon_mod]\n"
            f"impl Hooks for Mod {{\n{body}\n}}\n")
        return jport_verify.verify(self.port, CATALOG, src=self.port)

    def failed(self, res):
        return [c["check"] for c in res["checks"] if not c["ok"]]

    def test_good_port_passes(self):
        res = self.lib("    fn server_tick_post(&self, host: &mut dyn Host, event: &mut ServerTickPostEvent<'_>) {}")
        self.assertTrue(res["ok"], self.failed(res))

    def test_unknown_method_and_wrong_event_fail(self):
        res = self.lib("    fn not_a_hook(&self, host: &mut dyn Host, event: &mut FooEvent<'_>) {}\n"
                       "    fn server_tick_post(&self, host: &mut dyn Host, event: &mut OtherEvent<'_>) {}")
        detail = next(c["detail"] for c in res["checks"] if c["check"] == "Hooks methods match the catalog")
        self.assertIn("not_a_hook: not a Hooks method", detail)
        self.assertIn("event is ServerTickPostEvent, not OtherEvent", detail)

    def test_todo_marker_fails(self):
        res = self.lib("    // JPORT-TODO server_tick_post")
        self.assertIn("no unfinished stubs (todo!/unimplemented!/JPORT-TODO)", self.failed(res))

    def test_scaffold_fails_until_finished(self):
        plan = jport_plan.plan(analysis(fabric_api=["net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents"]),
                               MAPS, CATALOG)
        hooks = jport_port.mapped_hooks(plan, CATALOG)
        (self.port / "bundle/src/lib.rs").write_text(jport_port.lib_rs(plan, hooks))
        res = jport_verify.verify(self.port, CATALOG, src=self.port)
        self.assertFalse(res["ok"])
        self.assertEqual(self.failed(res), ["no unfinished stubs (todo!/unimplemented!/JPORT-TODO)"])

    def test_old_format_and_bad_pins_fail(self):
        (self.port / "bundle/horizon-mixin.toml").write_text("")
        t = self.port / "bundle/horizon-mod.toml"
        t.write_text(t.read_text().replace(jport_verify.MIXINS_COMMIT, "abc").replace("[native]", "[native]\nextra = 1"))
        res = self.lib("    fn server_tick_post(&self, host: &mut dyn Host, event: &mut ServerTickPostEvent<'_>) {}")
        self.assertEqual(set(self.failed(res)), {"no horizon-mixin.toml (old format)", "[native] has no unknown keys",
                                                 "[native] mixins is the 40-hex mixins pin"})

    def test_test_flag_needs_tests(self):
        self.lib("    fn server_tick_post(&self, host: &mut dyn Host, event: &mut ServerTickPostEvent<'_>) {}")
        res = jport_verify.verify(self.port, CATALOG, src=self.port, cargo_test=True)
        self.assertIn("behaviour tests written (#[test] through dispatch_<hook>)", self.failed(res))

    def test_rust_id(self):
        self.assertEqual(jport_port.rust_id("Better-F3"), "better_f3")
        self.assertEqual(jport_port.rust_id("3dskin"), "m_3dskin")


if __name__ == "__main__":
    unittest.main()
