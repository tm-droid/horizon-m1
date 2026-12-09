"""Build one native mod package against a prebuilt game folder and install it beside the folder's executable,
the way tools/prebuilt_game.py `smoke` does for its starter mods (same rustc flags, entry template, records).
usage: jport_install.py CHECKOUT OUT BUNDLE INSTALLED (CHECKOUT: the git copy the SDK was built from; OUT: its SDK folder)"""
import json
import re
import shutil
import sys
import tempfile
import tomllib
from pathlib import Path

checkout, out, bundle, installed = map(Path, sys.argv[1:5])
sys.path.insert(0, str(checkout / "tools"))
import prebuilt_game as pg  # noqa: E402

manifest = tomllib.loads((bundle / "horizon-mod.toml").read_text())
mod, version = manifest["id"], manifest["version"]
side = {"client": "Client", "server": "Server", "both": "Both"}[manifest.get("side", "both")]
deps = out / "deps"
identity = json.loads((out / pg.IDENTITY).read_text())
pg.assert_externs(out, identity["facade_crates"])
release = next(l.removeprefix("release: ") for l in identity["rustc"].splitlines() if l.startswith("release: "))
common = ["--edition", "2024", "-C", "prefer-dynamic", "-C", "opt-level=1", "-L", f"dependency={deps}",
          "-L", f"dependency={out / 'host'}", "-L", f"native={out / pg.NATIVE}"]
if installed.exists():
    shutil.rmtree(installed)
installed.mkdir(parents=True)
build = f"{identity['commit']} {mod} {version} {release}"
rows = {"NATIVE_BUILD": build, "MOD_ENTRIES": f'"{mod}" => crate::hooks,',
        "BUILT_MODS": f'mod_api::__private::native::BuiltMod {{ id: "{mod}", version: "{version}", side: mod_api::Side::{side} }},',
        "MOD_SLOTS": "", "MOD_REDIRECTS": ""}
entry = (out / pg.NATIVE_MODS_TEMPLATE).read_text()
for marker, value in rows.items():
    entry = entry.replace(f"/* {marker} */", value)
library = installed / f"{pg.dylib_prefix()}{mod}{pg.dylib_suffix()}"
with tempfile.TemporaryDirectory() as scratch:
    # The whole src/ tree, so the root's `mod` declarations (jport convert's jrt/, compat/, gen/) resolve.
    scratch = Path(scratch) / "src"
    shutil.copytree(bundle / "src", scratch)
    (scratch / f"{mod}_entry.rs").write_text(entry)
    (scratch / f"{mod}.rs").write_text((bundle / "src/lib.rs").read_text() + f'\n#[path = "{mod}_entry.rs"] mod entry;\n')
    pg.run(["rustc", *common, "-L", f"dependency={installed}", "--crate-type", "dylib", "--crate-name", mod,
            *pg.extern_args(deps, "mod_api"), "--extern", f"horizon_mod_host={pg.dylib(deps, 'horizon_mod_host')}",
            "-C", "link-arg=-Wl,-rpath,@executable_path", "-o", str(library), str(scratch / f"{mod}.rs")])
# The package beside the executable, as the launcher leaves it; its horizon pin is this build's commit.
package = installed / "horizon-native-mods" / mod
shutil.copytree(bundle, package, ignore=shutil.ignore_patterns("target", ".horizon", "Cargo.lock"))
text = (package / "horizon-mod.toml").read_text()
(package / "horizon-mod.toml").write_text(re.sub(r'(?m)^horizon = "[0-9a-f]{40}"', f'horizon = "{identity["commit"]}"', text))
record = {"file": library.name, "sha256": pg.sha256(library), "kind": "mod", "mod": mod, "identity": build}
shutil.copy2(out / pg.RUNTIME / pg.EXECUTABLE, installed / pg.EXECUTABLE)
(installed / "native-mods.json").write_text(json.dumps({"libraries": [record]}))
for lib in pg.runtime_libraries(out):
    shutil.copy2(lib, installed / lib.name)
print(f"installed {mod} {version} ({library.name}) beside {installed / pg.EXECUTABLE}")
