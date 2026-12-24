# chonkGene (肉肉賴桌)

A gang of chubby desktop pets that lounge on your desktop all day being cute.

<p align="center"><img src="docs/media/hero.gif" alt="The pets on a desktop: running, sliding along on their bellies, one floating under a bunch of balloons" width="100%"></p>

<p align="center"><img src="docs/media/family.png" alt="All eighteen pets sitting in two rows, each with its default name" width="100%"></p>

- **Eighteen pets**: a Shiba Inu, a Munchkin cat, a Scottish Fold, a sand cat, a nine-tailed fox, an owl, a chick, a duckling, a baby penguin, a long-tailed tit, a red panda, a giant panda, a Formosan black bear, a koala, a capybara, a guinea pig, a dwarf rabbit and a sea otter, each with its own personality, ways of sleeping and small habits (the fox is a bossy big sister to the others, and tsundere to you).
- **Touch them**: bellies squish and jiggle; every pet has spots it loves (a cat's chin and belly, the Shiba's tail base) and spots it would rather you left alone; keep poking and some roll over laughing while others look thoroughly fed up. The Munchkin's belly is a trap.
- **Hugs and pats**: double-click a pet's shoulders or back (or 抱抱 in its menu) and a child's see-through hands hold it by its sides, pressing into its fur; 摸摸頭 brings a hand down to pat its head and stroke it while it leans in, eyes shut. The pets hug each other too, and the fox bear-hugs whoever it likes.
- **They get about**: walking, running, sliding along on their bellies, gliding down from window tops, flying off under balloons or a bamboo-copter; they hop onto windows and ride along when you move them.
- **Their own little scenes**: the duckling's pond with a golden beach (everyone wades in for a water fight), a hot spring they all soak in (the cats from a warm rock, the chick in a bucket), a sunbeam for the cats, a bone, seeds, a butterfly, bamboo for the panda, a hole in the sand for the sand cat, the 肉肉舞 in a spotlight.
- **Like people, now and then**: reading, making tea, watching TV, tai chi, knitting, off to work with a briefcase.
- **The fox's magic**: freezing the others in a bubble of light, thunder, gravity, blessings, calling everyone over; with a GPU she also takes a human form, in four looks.
- **Irrational mode** (on by default): with two or more pets they squabble over small things and always make up with a hug; the chick and duckling talk past each other (雞同鴨講).
- **They sleep**: snot bubbles, sleep talk, bellies rising and falling; wake them gently and all is well, shake them awake and they get grumpy.
- **Sound mode** (on by default): real animal recordings, a little tune for the dance; muted automatically in full screen.
- **Your pets, your way**: names, coat, body shape (slightly chubby by default), size (one click for all of them), personality, the look in their eyes, bedtime; every habit, scene and spell can be switched off, for all of them or for one.
- **More pets than room on the desktop**: drag their names between 「出場中」 and the den and into the order you like, double-click one to keep it out for good, or let them take turns at random (off by default); one going back to the den waves goodbye and the next pops up in its place.
- **Doesn't get in the way**: clicks pass through transparent areas; pets hide in full screen; one key hides them all.
- **Portable**: unpack and run on Windows and Linux; no administrator rights, no network access.

<table>
<tr><td><img src="docs/media/pond.gif" alt="Pets wading in the pond, golden sand round it"></td></tr>
<tr><td><img src="docs/media/hugs.gif" alt="Hugs: two pets cheek to cheek, the fox's bear hug, a cat lifted up under its front legs and hanging long, the Shiba rocked on its back in your hands"></td></tr>
<tr><td><img src="docs/media/touch.gif" alt="Touch: a cat's chin, the Shiba's tail base, a paw it does not want touched, the Munchkin's belly trap"></td></tr>
</table>

The UI and everything the pets say come in Traditional Chinese, Japanese and English, following your system's language unless you pick one.

## Status

`0.6.0-beta.1` is the first public test version (the `0.5.0` betas are withdrawn). See [docs/PLAN.md §8](docs/PLAN.md#8-phases) for what is in it and what is left.

## Trying it

Download the archive for your system from [Releases](https://github.com/ragnarokmin0714/chonkGene/releases), unpack it and run `chonkGene.exe` (Windows) or `chonkgene` (Linux). Settings and pets are kept in the `chonkGene-data` folder next to it.

- Click a pet to poke it; keep poking and it laughs belly-up or looks thoroughly fed up. Hold a finger on a spot it loves; double-click its head for a pat, a front paw to shake it, its shoulders or back for a hug.
- Drag to lift it, shake it, let go to throw it.
- Right-click a pet for its menu: hug, pat, snacks, sleep; things to ask it (the fox's spells among them) and things to play (hide-and-seek, its scenes, toys); settings opened on that pet (name, look, goodbye). Everyone's size is in the settings.
- Ctrl+Alt+P hides every pet; press it again to bring them back.

### Command-line options

| Option | What it does |
|---|---|
| `-g`, `--gpu-check` | Measures how fast your GPU draws the pets, writes `report.txt` and sample frames into a `chonkGene-gpu-check` folder next to the program, then opens that folder. If the pets look slow or choppy, send `report.txt` along with your report. |
| `--data DIR` | Keeps settings and pets in `DIR` instead of `chonkGene-data`. |
| `--stats` | Prints CPU and memory use to the terminal every 5 seconds (Linux: the Windows build has no console). |
| `--menu-entry`, `--no-menu-entry` | Linux: puts 肉肉賴桌 with its icon in the desktop's app menu, or takes it out again. |
| `-h`, `--help` | Lists these options in the terminal (Linux, as `--stats`). |

For example, `chonkGene.exe -g` on Windows, `./chonkgene -g` on Linux.

Builds of the latest push are kept 14 days under [Actions](https://github.com/ragnarokmin0714/chonkGene/actions).

Building from source: `cargo run --release -p chonkgene`. The pets are 3D models in `assets/species/<id>/model.ron`; `cargo run --release -p chonkgene-render --example sprites -- shiba out` renders every pose of one into `out/` for a look.

## Platforms

Windows 10/11 and Linux (x86_64, aarch64; X11 and Wayland sessions).
Some features are reduced in Wayland sessions; see [docs/PLAN.md §4](docs/PLAN.md#4-platform-support-matrix).

## Licences

The font, the recordings and the crates built into the program are credited in [licenses/](licenses/). After a change of dependencies, `python3 tools/licenses/third_party.py` rewrites the list of crates; CI checks that it is up to date.
