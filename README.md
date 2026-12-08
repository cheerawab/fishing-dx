# 釣魚對決 DX

LEGO MINDSTORMS EV3 主機上的雙人釣魚遊戲，用 [EV3 Studio](https://github.com/cheerawab/ev3-studio) 的 `.ev3s` 語言寫成。這個 repo 放遊戲本身和它的回放網頁。

> 和 LEGO 集團沒有關係。LEGO、MINDSTORMS 是 LEGO 集團的商標。

## 怎麼玩

需要的零件：EV3 主機、兩顆大型馬達、兩個觸碰感測器。預設 P1 接馬達 B 和感測器 1，P2 接馬達 C 和感測器 2；接在別的連接埠也可以，到設定裡改。

1. 用 EV3 Studio 開啟 `fish_duel_dx.ev3s`，下載到主機執行。這個遊戲只能編譯成 `.rbf` 執行，不適合匯出成 EV3 Lab 的 `.ev3`（積木太多，中文字也顯示不出來）。
2. 開始畫面上方會顯示目前的接法，例如 `P1:B+1` 是 P1 用馬達 B 和感測器 1。
3. 用手轉馬達把魚鉤放下去或收上來；魚游到魚鉤時按觸碰感測器提竿；釣到的魚會拉馬達，把線收回船上才算分。
4. 一局預設 60 秒，最後 15 秒分數加倍。

水裡有什麼：

| 東西 | 說明 |
|---|---|
| 小魚、條紋魚 | 1 分、2 分，在淺處 |
| 大魚、金魚 | 5 分、8 分，只在深處出現；拉力大，被拖到底會跑掉 |
| 連續釣到 | 連續釣上來不失手，下一條多 1 分，最多多 3 分（分數列下方的小方塊就是目前的加成）。魚跑掉、被吃、釣到靴子、被水母螫到都會歸零 |
| 舊靴子 | 釣上來扣 3 分，看清楚再提竿 |
| 寶箱 | 在海底，2 分，另外隨機給一個效果：對手的線纏住 4 秒（鉤上的魚也會跑掉），或自己 8 秒內分數加倍 |
| 鯊魚 | 會吃掉鉤上的魚，出現前會有驚嘆號 |
| 水母 | 慢慢漂過，魚線碰到就麻痺 2 秒、鉤上的魚跑掉；把魚鉤收到水母上方就能躲開 |

主機按鍵：

| 畫面 | 按鍵 |
|---|---|
| 開始畫面 | 中鍵開始，右鍵進設定，左鍵進教學 |
| 教學 | 右鍵下一步，中鍵離開 |
| 設定 | 上下選項目，左右改值，中鍵返回 |
| 比賽中 | 中鍵暫停／繼續 |
| 結果畫面 | 中鍵再玩，下鍵顯示回放 QR code，上鍵顯示完整回放的 QR code |

設定有九項，畫面一次顯示五項，往下按會捲動：回合時間（60／90／30 秒）、玩家（2 人，或一個人對電腦，電腦分「易」和「難」）、配樂、音效、鯊魚水母，以及 P1 馬達、P1 感測器、P2 馬達、P2 感測器的連接埠（馬達 A 到 D，感測器 1 到 4；兩位玩家不能選同一個）。

設定只保留到程式結束。想讓連接埠永久改掉，可以改遊戲檔裡的 `var o_m = [1, 2]`（馬達，0 到 3 是 A 到 D）和 `var o_t = [0, 1]`（感測器，0 到 3 是 1 到 4）。

一個人玩時電腦當 P2，不需要接 P2 的馬達和感測器。

教學模式給一位玩家用（P1 的馬達和感測器），共 10 步：前三步是實際放鉤、提竿、收線，做到了會自動往下；後面每一步會出現那一步在講的東西（大魚、靴子、水母、鯊魚、寶箱），可以直接試。教學不計分、不錄回放。

## 回放

結果畫面可以把這一局變成 QR code，用手機掃描後在 <https://cheerawab.github.io/fishing-dx/> 重看，還能存成影片。

- **下鍵（一張 QR code）**：記錄比數和最多 44 個事件（誰在什麼時候釣到什麼、魚跑掉、被吃、被螫、鯊魚出現），時間只準到約 1 秒。網頁依這些事件重建畫面，魚和魚鉤的中間動作是補的，沒有配樂。
- **上鍵（幾張 QR code）**：記錄兩位玩家每 0.1 秒的操作。網頁會提示在主機上按中鍵翻頁，全部掃完後用同一個遊戲程式在模擬器裡照著重玩一遍，畫面和聲音都是重新算出來的。

QR code 是主機自己算的，編碼器（含 Reed-Solomon）也是用 `.ev3s` 語言寫的。

注意：完整回放要靠網站上有同一版的遊戲程式（`site/replay/programs/`）才能重播。改過遊戲之後，舊版程式產生的 QR code 網站就讀不到了。

## 檔案

| 路徑 | 內容 |
|---|---|
| `fish_duel_dx.ev3s` | 遊戲（由 `game/build.py` 產生，不要直接改） |
| `game/game.ev3s.in` | 遊戲的原始檔 |
| `game/art.py` | 像素圖，轉成繪圖積木 |
| `game/qr.py`、`game/qr10.py` | 兩種 QR code 的編碼器 |
| `game/replay.py`、`game/replay.ev3s.in` | 操作錄製和壓縮 |
| `game/webpage.py` | 把遊戲的繪圖積木轉成網頁用的 JavaScript |
| `site/` | 回放網頁（GitHub Pages） |
| `crates/ev3-replay` | 網頁用來重播的模擬器（WebAssembly） |
| `crates/checks` | 在模擬器裡用機器人玩整局的測試，和打包工具 |
| `web-tests/` | 回放網頁的測試 |
| `NOTES.md` | 開發過程的紀錄（英文） |

## 修改遊戲

語言、編譯器和模擬器都來自 EV3 Studio。建置腳本需要一份 EV3 Studio 的原始碼，預設找隔壁的 `../ev3-studio`，也可以用環境變數 `EV3_STUDIO` 指定。

```sh
python3 game/build.py                         # 產生 fish_duel_dx.ev3s、site/replay/*.gen.js、site/replay/programs/
FISH_DX_FIXTURE=1 cargo test --workspace      # 機器人玩整局，並更新 site/replay/testdata/round.json
wasm-pack build crates/ev3-replay --release --target web --out-dir ../../site/replay/vm --no-pack
(cd web-tests && npm install && npm test)     # 回放網頁的測試（需要上一步的 WebAssembly）
```

推上 `main` 之後，GitHub Actions 會把 `site/` 發佈到 GitHub Pages。

`Cargo.toml` 裡 EV3 Studio 的版本是用 commit 固定的；要用 EV3 Studio 的新功能時，把 `rev` 換成新的 commit。

## 授權

程式碼採 MIT 授權。畫面上的中文字取自開源點陣字型「俐方體11號」（SIL OFL 1.1，見 `site/replay/OFL.txt`）；網頁讀 QR code 用的 jsQR 採 Apache 2.0 授權（`site/replay/vendor/`）。
