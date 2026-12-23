**Windows 11.** Download the zip for your PC, unzip it and run `ez-md.exe`. No installer, nothing to compile.

| Your PC | Download |
|---|---|
| Most Windows PCs (Intel or AMD processor) | `ez-md-{VERSION}-windows-x64.zip` |
| ARM PCs (Snapdragon, Surface Pro X, Copilot+ ARM laptops) | `ez-md-{VERSION}-windows-arm64.zip` (not tried on ARM hardware yet) |

Not sure? Open **Settings > System > About** and read **System type**: "x64-based processor" means x64, "ARM-based processor" means arm64.

The app is not code-signed yet, so the first launch may show "Windows protected your PC". Choose **More info**, then **Run anyway**.

Each zip has a `.sha256` file beside it. In PowerShell, `Get-FileHash <zip>` should print the same hash as the first word of that file (in capitals).

For scripts: `windows-x64` is built for `x86_64-pc-windows-msvc` and `windows-arm64` for `aarch64-pc-windows-msvc`.
