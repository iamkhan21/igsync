// After `tauri build`: copy the installer from deep inside src-tauri/target to ./release.
import { copyFileSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";

const from = "src-tauri/target/release/bundle/nsis";
const to = "release";
rmSync(to, { recursive: true, force: true });
mkdirSync(to);
for (const f of readdirSync(from).filter((f) => f.endsWith(".exe"))) {
  copyFileSync(join(from, f), join(to, f));
  console.log(`release/${f}`);
}
