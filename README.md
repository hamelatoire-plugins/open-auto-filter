# Open Auto Filter

An auto filter in the style of a stock DAW auto filter, in VST3 and CLAP formats (plus Audio
Unit on macOS), written in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug) and
egui: a resonant filter whose cutoff is swept by an LFO, locked to your song's tempo if you
like, and by an envelope follower.

<img src="docs/screenshots/plugin.png" alt="Open Auto Filter's simple view sweeping a resonant low-pass over a drum loop: the filter curve at the knob's cutoff in grey and at the modulated cutoff in blue, the LFO's sine with a dot where it is now, the envelope bar, input and output meters, and one row of knobs: cutoff, resonance, LFO rate and depth with the Hz and sync switches, mix and output" width="760">

- **Simple and advanced views.** The simple view shows the mode, cutoff, resonance, the LFO's
  rate and depth, mix and output. The advanced view adds the slope, drive, the LFO's shape,
  phase, stereo and retrigger, and the envelope follower. Hidden controls keep working, and the
  simple view names any that are changed, so nothing shapes the sound out of sight. The view is
  saved with the session.

<img src="docs/screenshots/advanced.png" alt="Open Auto Filter's advanced view: the left and right channels' cutoffs in blue and purple, and the filter, LFO, envelope follower and output sections with every knob, the LFO shapes and the sidechain switch" width="760">

- **Low-pass, high-pass, band-pass and notch** modes, at **12 or 24 dB/oct**.
- **Cutoff** from 20 Hz to 20 kHz, **Resonance** from flat to a narrow 26 dB peak, and
  **Drive**, a soft saturation before the filter.
- An **LFO** with sine, triangle, saw up, saw down, square and sample & hold shapes, at a
  **rate** from 0.01 to 40 Hz or **synced** to the host's tempo from 8 bars to 1/32 (straight,
  dotted or triplet), with **Depth** up to ±6 octaves, a **Phase** offset, a **Stereo** phase
  offset between left and right, and **Retrigger** on transport start. Synced, it follows the
  song position, so it sweeps the same way on every playback.
- An **envelope follower** that opens (or, with a negative **Amount**, closes) the filter as the
  level rises, with **Attack** and **Release**, following the track or an external
  **sidechain** input.
- **Mix** of the filtered sound with the dry one, and **Output** gain.
- **Twelve factory presets** in the menu at the top, in both views: slow and stereo sweeps
  (Slow Sweep, Wide Drift, Notch Swirl), tempo-synced wobbles and rhythms (Quarter Wobble,
  Eighth Wobble, Triplet Bounce, Sixteenth Chop, Random Steps, Four-Bar Riser) and envelope
  filters (Funk Quack, Envelope Bloom, Dark Pump). They leave the mix, output and sidechain
  switch where they are, can be undone like a knob move, and the menu shows the preset's name
  until a knob moves.
- **User presets**: **Save** the current settings under a name, pick them from the same menu
  under the factory presets, and **Delete** them. Each is a JSON file you can back up or
  share, in `Documents\Hamelatoire\Open Auto Filter\Presets` on Windows,
  `~/Documents/Hamelatoire/Open Auto Filter/Presets` on Linux and
  `~/Library/Audio/Presets/Hamelatoire/Open Auto Filter/Presets` on macOS; **Folder** opens it.
  The menu remembers the preset with the project. See [ADR 0015](docs/adr/0015-user-presets.md).

<img src="docs/screenshots/presets.png" alt="The preset menu open at the top of Open Auto Filter's simple view, listing Slow Sweep, Wide Drift, Notch Swirl, Quarter Wobble, Eighth Wobble, Triplet Bounce, Sixteenth Chop, Random Steps and Four-Bar Riser, with the mode buttons on the row below" width="760">

- The **filter's response** at the knob's cutoff and at each channel's cutoff as it moves now,
  with the LFO's sweep shaded (drag the handle sideways for the cutoff, up or down for the
  resonance), the **LFO's shape** with where each channel is in it, the envelope, and
  **input and output meters**.
- Mono or stereo. Drag the corner to resize the window. Drag a knob up or down to turn it, hold
  Shift for fine steps, and double-click to reset it.
- **Keyboard**: Tab moves between the controls, with a ring around the focused knob. The arrow
  keys turn it by 1 %, Page Up and Down by 10 %, Shift a tenth as far. On the filter handle,
  left and right move the cutoff and up and down the resonance. Every label reads at 4.5:1 or
  better, and the right channel is dashed, not only purple. See
  [ADR 0020](docs/adr/0020-accessibility.md).
- **Updates**, a menu at the top: turn on **Check for updates** and, at most once a day, the
  plugin asks GitHub for the latest release and says when a newer one is out, with a link to
  its page. Off by default; it sends only your IP address and the plugin's version, and never
  downloads or installs anything. See [ADR 0017](docs/adr/0017-opt-in-update-notice.md).

## How it works

The filter is a trapezoidal (TPT, "zero-delay-feedback") state-variable filter, which stays
stable and smooth while its cutoff moves every sample. The LFO and the envelope add octaves to
the cutoff, which is then clamped to a safe range below Nyquist. Each block reads the host's
tempo and position, so a synced LFO lands on the beat. [`src/filter.rs`](src/filter.rs),
[`src/lfo.rs`](src/lfo.rs) and [`src/envelope.rs`](src/envelope.rs) are the building blocks,
each with its own tests; [`src/auto_filter.rs`](src/auto_filter.rs) wires them together.
Nothing is allocated on the audio thread.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle auto_filter --release
```

This writes `target/bundled/AutoFilter.vst3` and `AutoFilter.clap`. On Windows, copy them to
`C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `AutoFilter.component`, an Audio Unit for Logic, GarageBand and other
hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal auto_filter --release`. CI checks it with Apple's `auval`.

It also has `AutoFilter AUv3.app`, an app that carries the same plugin as an AUv3 extension,
for hosts that load only AUv3 and to run the plugin sandboxed, out of the host's process. Put
it in `/Applications` and open it once so macOS lists the extension. It needs macOS 12, and its
user presets live in its sandbox, apart from the other formats. Build it with
`./au/build-auv3.sh`, which needs Xcode. See [ADR 0019](docs/adr/0019-auv3-through-clap-wrapper.md).

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin auto-filter-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to filter it. If
WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size` to match the
interface, such as `--sample-rate 44100 --period-size 1024`. The standalone has no transport
(a synced LFO runs at 120 BPM) and no sidechain input.

### Installing on Windows with the wizard

Download `open-auto-filter-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-auto-filter/releases/latest) and
run it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle auto_filter --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-auto-filter-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-auto-filter/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit), and the
**Audio Unit v3** app to `/Applications` (open it once so hosts list it),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-auto-filter
sudo pkgutil --forget com.hamelatoire.open-auto-filter.vst3   # and .clap, .au, .auv3
```

To build the package yourself on a Mac, bundle the plugin and the Audio Unit as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0014](docs/adr/0014-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-auto-filter/releases/latest):

- Debian and Ubuntu: `open-auto-filter-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-auto-filter-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-auto-filter-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/AutoFilter.vst3` and `/usr/lib/clap/AutoFilter.clap`, where
hosts look by default. Installing needs root. Remove the plugin with the same package manager:
`sudo apt remove open-auto-filter`, `sudo dnf remove open-auto-filter` or
`sudo pacman -R open-auto-filter`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0016](docs/adr/0016-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests check that the low-pass attenuates highs and the high-pass lows at both slopes, that
each is 3 dB down at the cutoff and falls at 12 or 24 dB/oct, that band-pass and notch centre
on the cutoff, that resonance makes a peak at the cutoff, that the curve the editor draws
matches the processed audio, that the filter stays stable and finite at full resonance while
sweeping between the extreme cutoffs at 22.05 to 192 kHz, that it decays to exact zero without
denormals, the cutoff clamp below Nyquist, the synced rates (dotted and triplet included), the
LFO's shapes, phase locking to the song position and retrigger, the envelope's attack and
release, that modulation is in octaves, the stereo phase offset, the sidechain, the mix and
drive, that nothing produces NaNs even from NaN or infinite input or through any preset, that
every preset names real parameters in range and is recognised once applied, that user presets
round-trip through their files, survive unknown and missing parameters, skip bad files and get
safe file names, and that processing never allocates.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-auto-filter/releases), add
a label to the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, the Windows and macOS
installers, and the Linux packages (.deb, .rpm and Arch). To publish a specific version, push a tag such as `v0.2.0`. See
[ADR 0009](docs/adr/0009-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
