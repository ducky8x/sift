# sift

a small, fast seed finder for minecraft java 1.16.1. pick what you want near spawn, press find now, and double-click a seed to copy it. it keeps the 40 closest seeds for each kind of start and keeps improving the list for as long as it runs.

it's meant for practice seeds. don't use found seeds for random seed runs.

## getting it

on an apple silicon mac, grab the zip from the [releases page](https://github.com/riye-prog/sift/releases), unzip it and drag sift into applications. it isn't signed with apple, so the first time macos will refuse to open it. go to system settings, privacy & security, and press open anyway.

anywhere else, build it yourself. you need rust (1.99 or so):

```
git clone https://github.com/riye-prog/sift.git
cd sift
cargo run --release
```

the finished program ends up at `target/release/sift`, and you can copy that anywhere. it should build on windows and linux too, but only macs have been tried.

there are two extra modes for the terminal:

```
target/release/sift find 10
target/release/sift bench 10
```

`find` prints seeds for the default filter after that many seconds. `bench` measures all three effort levels.

## what you can set

**start**
- village, ruined portal, shipwreck, desert temple or buried treasure. it takes turns between the ones you tick.
- how far it can be from spawn.
- the least iron in the blacksmith, ship, treasure or temple chests. nuggets count as a ninth. portals ignore this one.
- whether the village needs a blacksmith.
- whether the portal can be finished and lit: above ground, a lighter in the chest, enough obsidian to finish the frame, no crying obsidian in the way.

**chest loot**
- any item that can turn up in those chests, how many you want, and for enchanted things which enchantment and level. so for a looting 3 sword in a ruined portal: pick ruined portal, golden sword, looting, 3, then press add.
- everything you list for a start has to be there together. it also tells you roughly how rare that is.
- adding your first item switches the search to just that kind of start. tick the others again on the start tab if you want them too.

**nether**
- how far the bastion and fortress can be, which bastion types are fine, and no basalt deltas. it's measured in the nether, from where a portal built at the start comes out.

**performance**
- low uses a quarter of your cores at low priority, so it's the one to use while you play. medium uses half, high uses all of them. the search never touches the gpu, and the whole thing takes about 100 mb of memory with the window open.

in the list, click a column to sort by it, and rest the mouse on a seed to see coordinates and everything in its chests. save list adds the seeds to `sift seeds.txt` in your home folder.

the window uses tahoma if your computer has it (macs and windows do), otherwise something close.

## why it's quick

- nearly everything depends on only the lower 48 bits of a seed, so one bad structure seed rules out 65,536 world seeds at once. that's what the seeds/s number counts: seeds checked or ruled out, not worlds generated one by one.
- it doesn't try seeds in order. it solves the random number generator for seeds that already put a bastion, fortress or start in a good spot, and skips the rest.
- the upper 16 bits only change overworld biomes. a cheap guess picks the promising ones, and the exact biome and spawn code runs last.
- it learns while running how picky to be, so half the time goes to finding candidates and half to finishing them.

## what's exact and what isn't

structure spots, biomes, terrain height, village layouts and loot (enchantments too) are checked against answers recorded from the real 1.16.1 code (`cargo test --release`). a few things to know:

- spawn is worked out from the terrain, so it's the right chunk and usually the right block. trees and biome edges can shift it a few blocks.
- blacksmith iron is a minimum. some villages have a second smith.
- the guessing step skips some good seeds. it won't show you a wrong one, but it isn't an exhaustive search.
- jungle temples aren't included, and neither are underground, underwater or half buried desert portals when "portal can be lit" is on.
- caves, ravines and lakes aren't simulated, so once in a while one will have eaten part of something.
