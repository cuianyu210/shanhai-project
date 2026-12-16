# Shanhai Project · Duel at Tanggu

**Take all the time you need to think. Every card you play brings the Sun Crow one step closer to striking.**

In this turn-based card duel inspired by the Chinese *Classic of Mountains and Seas*, a five-tailed beast called Zheng steps between you and Jinwu, the three-legged Sun Crow. You choose how Zheng fights back.

[中文](README.md) · [Build from source](#build-from-source) · [Early Windows demo](https://github.com/cuianyu210/shanhai-project/releases/tag/v0.0.1-Alpha) · [Report an issue](https://github.com/cuianyu210/shanhai-project/issues)

![Zheng finishes a five-tail combo during the tutorial](docs/media/tanggu.gif)

The clip shows the current tutorial. The December 10, 2026 [Alpha download](https://github.com/cuianyu210/shanhai-project/releases/download/v0.0.1-Alpha/Shanhai_demo.zip) is an earlier build with different art and rules. The game UI is in Chinese.

## Same hand, different outcome

Claw (挥爪) deals 6 damage. Tail Guard (盘尾) gives 6 shield. They cost one energy each. Play both and the order determines the bonus:

| Order | Extra effect |
|---|---|
| Claw → Tail Guard | Another 6 shield and one charge of Weak on Jinwu |
| Tail Guard → Claw | Another 10 damage |

With one card left on Jinwu’s counter, the attack comes **between** your cards. Will you survive if you play Claw first? In the duel, you have four seconds between combo inputs. The clock pauses while Jinwu forces you to wait.

| First form | Temporary evolution |
|:---:|:---:|
| [![Zheng in the first form](docs/media/zheng-1.jpg)](docs/media/zheng-1.jpg) | [![Zheng after evolving](docs/media/zheng-2.jpg)](docs/media/zheng-2.jpg) |

## Playing the prologue

The guided tutorial flows into a fresh duel. Each form has a 20-card deck and six combos. After either ending you wake at an inn in the Tanggu region. Walk with WASD, walk north into doorways and south to leave, talk with E and use Esc to dismiss dialogue or adjust volume. Visit the inn, a family home, the herb shop, the weaving workshop and the fishing cottage. After reaching Tanggu, use Esc → 保存并退出游戏 (Save and Quit) or close the window normally. The next launch resumes your progress during a different village activity. Move to take control immediately. The opening duel does not support mid-battle saves.

**A day in Tanggu:** Press B for the bag and guide. South of the inn, stand on a plot and press E to till, sow and water; Q switches seeds. Refill at the well. Confirm rest at the inn bed and harvest watered cabbage the next morning. At the eastern riverbank, press E to cast and again in the green or gold band to reel in. At the blue awning east of the well, press E to open the market, E to sell the harvest and fish, or 1 / 2 to buy seeds.

- Drag a targeted attack onto Jinwu. Drag other cards to the center. Right-click to cancel.
- Press **F1** for combos and **Esc** for audio settings. Opening a panel does not pause the combo timer.
- Click **结束回合** to end the turn. Jinwu takes its announced action even if it already attacked this turn.
- The optional [Windows companion](tools/Shanhai.Advisor) can join mid-battle. It compares candidate moves over 32 simulated continuations each. It never plays cards for you.

## Build from source

Use Windows x64, PowerShell 7, Rust 1.94+ with the MSVC toolchain, and Godot 4.7.2 Mono. Set `godot` to your Godot console executable on PATH.

```powershell
git clone https://github.com/cuianyu210/shanhai-project.git
cd shanhai-project
./tools/install_wwise.ps1
cargo build --locked --manifest-path rust/Cargo.toml
godot --headless --editor --path . --import --fixed-fps 1000000
godot --path .
```

The installer verifies the [Wwise integration archive](https://github.com/alessandrofama/wwise-godot-integration/releases/tag/wwise_v2026.1.5) before extracting the Windows files. To use an existing download, pass `-Archive 'path/to/wwise-2026.1.5-for-godot.zip'`. The SoundBanks are included. Wwise Authoring is only needed to rebuild them.

The [combat model](rust/src/duel.rs) runs independently of rendering. Try `cargo test --locked --manifest-path rust/Cargo.toml`, inspect the [card and encounter data](content/opening.json), or follow the [move simulations](rust/src/duel/forecast.rs).

If the duel gives you an idea for a game of your own, a **Star** helps others find the project.

[GPL-3.0](LICENSE) · [Audio credits](docs/音频制作.md) · [Design notes in Chinese](docs/玩法设计.md)
