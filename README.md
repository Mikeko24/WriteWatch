# WriteWatch

Find out which Windows processes are writing to disk, how much they write, and which files they touch. WriteWatch shows live activity and saves local history so you can investigate a spike after it ends.

**[Download WriteWatch.exe for Windows x64](https://github.com/Mikeko24/WriteWatch/releases/latest/download/WriteWatch.exe)** · [Release notes and checksums](https://github.com/Mikeko24/WriteWatch/releases/latest) · [Build from source](#build-on-windows)

![WriteWatch dashboard showing sample activity and top writers](screenshots/dark-dashboard.png)

## Run the portable app

1. Download **WriteWatch.exe** above. GitHub’s **Code** menu downloads the source files. The portable app runs without a Rust installation or a separate SQLite server.
2. Save the executable in a permanent folder before enabling startup or saved approval. The build is unsigned. In PowerShell, run `Get-FileHash .\WriteWatch.exe -Algorithm SHA256` and compare the result with the release checksum.
3. Open the app normally. Choose **Preview** to explore sample data without collecting writes. Exit preview before monitoring.
4. Choose **Start monitoring** and approve the Windows prompt for the collector using the same account. Keep the main app unelevated. Allow a few seconds for Event Tracing for Windows (ETW) to deliver the first samples.

## Investigate a write spike

1. On **Dashboard**, open **All drives** and check one or more volumes. Select **All drives** again to clear the filter.
2. Click a chart interval to see the top writers for that period. Expand a process to inspect file paths. Click the interval again to resume the moving window.
3. In **History**, use the calendar to pick dates, search by process or path, and open a day for details. **Export CSV** saves matching minute rows. **Settings → History storage** offers a full export.
4. Use **Pause monitoring** to stop collection and flush pending samples. Double-click the tray icon to restore the window. Use **Exit WriteWatch** to quit completely.

## Resource usage

![Windows Task Manager showing WriteWatch at 0% CPU, 80.4 MB memory, 0 MB/s disk and 0 Mbps network](screenshots/task-manager.png)

Task Manager reported **80.4 MB of memory** and **0% CPU** for the displayed process at the instant shown. This snapshot does not measure peak usage or the separate collector. Resource use varies with workload, query range and the number of files tracked.

## Preferences

- **Appearance** lets you choose a theme, select display units and disable animations.
- **Start WriteWatch with Windows** opens the app at sign-in. **Monitor on launch** controls whether it starts collecting automatically.
- **Remember collector approval** registers an on-demand Windows scheduled task after approval. The task uses a protected collector copy under Program Files and is tied to the app path. Disable the option to remove the task. If you move the app, Windows can ask for approval again. To refresh an older collector, stop monitoring and turn the option off and back on.


## Reading the data

- The blue line sums logical write requests. The pink line shows the largest process total in each interval. Its process can change between intervals. Applications with the same executable name are grouped.
- ETW can show both a buffered write and a subsequent paging write. WriteWatch excludes paging I/O to reduce duplicate counting. This can omit memory-mapped activity. These figures cannot measure physical NAND writes or SSD endurance.
- The last minute uses one-second samples in memory. Longer views combine SQLite minute buckets with uncommitted samples. A partial current minute, monitoring gaps and loss reduce coverage. No sample means no measurement. Existing legacy totals have unknown coverage.
- Coverage counts complete sampled seconds across the requested period. The health loss counter aggregates ETW event and buffer loss, parser failures and queue overflows. It cannot tell how many bytes were lost.
- Units use decimal multiples. Writer percentages include processes outside the visible ranking. The details list retains up to 4,096 distinct paths per writer for a query. CSV reads all stored rows.
- Alerts are opt-in. Defaults are 512 MB in one sampled second, 90% drive usage and a shared 10-minute cooldown. Windows notification settings may suppress them.

## Data and privacy

The directory `%LOCALAPPDATA%\WriteWatchRust` holds `settings.json`, `history.db`, SQLite sidecars and exports. Existing installations in the former `%LOCALAPPDATA%\DiskScopeRust` directory continue to be recognized. Paths can reveal private information. Keep real exports and database files out of version control. History is local and unencrypted. The default retention is 30 days. Reducing it purges older rows. Clearing history leaves CSV exports alone. The per-user installer preserves data on uninstall.

The first run migrates the original writes table transactionally. Back up the directory with the app closed before upgrading. The old executable cannot read the new activity schema. Exclusions apply to new samples. Process names use commas, folder paths use semicolons.

## Build on Windows

Install stable Rust for x86_64-pc-windows-msvc, Visual Studio C++ build tools and the Windows SDK. Run in PowerShell from the project root.

```powershell
git clone https://github.com/Mikeko24/WriteWatch.git
cd WriteWatch
cargo fetch --locked
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --locked
cargo build --release --locked
.\target\release\WriteWatch.exe
```

### Optional installer

Install NSIS and put `makensis` on PATH. After building the release, run these commands from the project root.

```powershell
New-Item -ItemType Directory -Force dist\WriteWatch
Copy-Item target\release\WriteWatch.exe dist\WriteWatch\WriteWatch.exe
Copy-Item README.md dist\WriteWatch
makensis packaging\WriteWatch.nsi
```

NSIS is only needed for the installer. Run `cargo run --release --features qa -- --verify-etw` for a controlled write check that requires UAC. It compares the child PID, executable name, temporary path and 1,048,576 bytes, then writes the result to `target\etw-check.txt`. Rebuild without the QA feature before packaging.

## Troubleshooting

If UAC is canceled, retry Start. A standard account that needs another user's administrator credentials cannot use the same-user collector. If an interrupted collector leaves a trace behind, close WriteWatch and restart Windows before retrying. Reopen monitoring after drive-letter changes to refresh device mappings. File details can be unavailable for protected processes and unresolved device paths. A crash can lose the current ten-second database batch and buffered ETW events.

## Source and dependencies

[Cargo.toml](Cargo.toml) lists direct dependencies. [Cargo.lock](Cargo.lock) pins the resolved versions. Cargo downloads the crates during the build.

| Location | Responsibility |
| --- | --- |
| [src/main.rs](src/main.rs) and [src/app.rs](src/app.rs) | Startup, navigation and worker messages |
| [src/monitor](src/monitor) | ETW capture, process attribution and aggregation using ferrisetw |
| [src/database](src/database) | Bundled SQLite via rusqlite, migrations, history and retention |
| [src/ui](src/ui) | Desktop interface using eframe, egui and OpenGL |
| [src/system](src/system) | Windows integration, elevation, notifications and tray controls |
| [tests](tests) | Regression tests compiled into the binary test target |

## Contributing

Run the formatting, Clippy and test commands above before opening a pull request. For UI changes, include light and dark screenshots using Preview. For bugs, include the Windows version, WriteWatch version and steps to reproduce. Redact personal file paths and keep databases and CSV exports private.

## License

You may use the original WriteWatch code under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE), at your option.

Third-party components retain their own licenses. See [NOTICE](NOTICE), the [Windows dependency inventory and notices](THIRD-PARTY-LICENSES/windows-x64.txt), and the [Lucide and Feather notices](assets/lucide-LICENSE.txt).
