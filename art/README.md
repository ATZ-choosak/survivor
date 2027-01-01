# ไฟล์ภาพและโมเดลที่แก้ได้

แก้ไฟล์ในโฟลเดอร์นี้หรือใน `crates/game/assets/ui` และ `icons` ด้วยโปรแกรมอะไรก็ได้ ภาพทุกไฟล์ฝังอยู่ในตัวเกม แก้แล้วต้อง build ใหม่ (`cargo run --release`) จึงจะเห็น

| อยากแก้ | ไฟล์ | หลังแก้ |
|---|---|---|
| UI | `crates/game/assets/ui/*.png` | build |
| ไอคอน | `crates/game/assets/icons/*.png` | build |
| สัตว์ประหลาด บอส สัตว์ป่า มือ เครื่องมือ | `art/models/creatures`, `animals`, `tools` (`.fbx`) | `cook.py` ตามด้วยชื่อไฟล์ แล้ว build |
| ต้นไม้ หิน แร่ พุ่มไม้ | `art/models/plants/*.fbx` | `cook.py -- plants` แล้ว build |
| ลาย | `art/textures/{skins,materials,foliage}/*.png` | `cook.py -- skins` (หรือ `materials`, `foliage`) แล้ว build |
| เสียง | `crates/game/assets/sounds/*.ogg` หรือ `.wav` | build |
| เสียงบรรยากาศ | `crates/game/assets/ambience/*.ogg` | build |
| สิ่งก่อสร้าง ของบนพื้น ชิ้นส่วนเรือ | `art/models/{buildings,items,ship_parts}/*.fbx` | `cook.py -- props` แล้ว build |

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python-exit-code 1 --python tools/blender/cook.py -- crawler skins
```

ไม่ใส่ชื่อ = แปลงทุกไฟล์

## UI (`crates/game/assets/ui`)

ขนาดเป็น **2 พิกเซลต่อ 1 หน่วยบนจอ** ให้คงขนาดภาพเดิมไว้ พื้นหลังโปร่งใส ขอบภาพเผื่อที่ให้เงา 3 พิกเซล

**ยืดได้:** มุมคงเดิม ส่วนกลางถูกยืด อย่าวางลายสำคัญไว้กลางขอบ ตัวเลขคือความกว้างของมุมเป็นพิกเซล

| ไฟล์ | ใช้ที่ | มุม |
|---|---|---|
| `panel` | กรอบแผงใหญ่ ตรงกลางโปร่ง เห็น `slate` ข้างใต้ | 36 |
| `panel_edge` | เส้นขาวที่เกมย้อมสี ทอง เขียว แดง ทับบนกรอบ | 24 |
| `chip` | แผงเล็กหนึ่งบรรทัด | 20 |
| `alarm` | แผงแดงเตือนภัย | 22 |
| `label` | เงาหลังตัวหนังสือที่ลอยอยู่ในโลก | 20 |
| `slot`, `slot_hover`, `slot_ready`, `slot_lit` | ช่องของ: ปกติ, เมาส์ชี้, คราฟต์ได้, เลือกอยู่ | 24 |
| `button`, `button_hover`, `button_down` | ปุ่ม | 24 |
| `key` | ปุ่มคีย์บอร์ด | 18 |
| `bar`, `bar_fill` | ร่องของแถบ และเนื้อแถบ (สีเทา เกมย้อมสีเอง) | 10, 6 |

**ไม่ยืด:** `gauge` + `gauge_fill` เกจวงกลม, `socket` + `socket_ring` ช่องชิ้นส่วนเรือ, `valve` วาล์ว, `dial_day`, `dial_night`, `needle_day`, `needle_night` นาฬิกา (เข็มชี้ขึ้น หมุนรอบกลางภาพ), `sign` + `sign_arrow` หมุดนำทาง, `badge` วงเลข, `light` ไฟดวงเล็ก, `crosshair`, `hit`, `close`, `checkbox`, `checkbox_on`, `wound` แผล, `body` หุ่นในหน้ากระเป๋า (อย่าขยับท่า แผลวางตามตำแหน่งร่างกาย), `logo`, `paper` หน้าบันทึก (1 พิกเซลต่อหน่วย)

`slate` เป็นลายพื้นที่ปูต่อกัน ขอบต้องต่อกันได้ ภาพสีเทาหรือขาวคือภาพที่เกมย้อมสี

ระยะและตำแหน่งบนจออยู่ใน `crates/game/src/ui/` ความกว้างของมุมอยู่ใน `skin.rs` ภาพที่เพิ่มใหม่ต้องใส่ชื่อใน `pictures.rs` และห้ามซ้ำกับชื่อไอคอน

## ไอคอน (`crates/game/assets/icons`)

ภาพจัตุรัส 256×256 พื้นหลังโปร่งใส ชื่อไฟล์คือชื่อของ เปลี่ยนภาพโดยใช้ชื่อเดิมได้เลย เกมย่อให้เองเมื่อเริ่ม

ไอคอนชุดนี้ถ่ายจากโมเดล 3 มิติด้วย `tools/blender/icons.py` ส่วน UI มาจาก `tools/blender/ui.py` **สองคำสั่งนี้เขียนทับไฟล์** ถ้าวาดเองแล้วให้ใส่เฉพาะชื่อที่อยากทำใหม่ เช่น `icons.py -- wood stone`

## เสียง (`crates/game/assets/sounds`)

ชื่อไฟล์คือ `<ชื่อเสียง>_<เลข>.ogg` เช่น `step_sand_1.ogg` เกมสุ่มเล่นหนึ่งไฟล์จากเลขทั้งหมดของชื่อนั้น จะมีกี่ไฟล์ก็ได้แต่ต้องมีอย่างน้อยหนึ่ง

- เปลี่ยนเสียง: วางไฟล์ใหม่ทับชื่อเดิม แล้ว build เปลี่ยนจาก `.ogg` เป็น `.wav` ต้องลบไฟล์เดิมออกด้วย ไม่อย่างนั้นเกมจะสุ่มทั้งสองไฟล์
- ยาว 0.03–12 วินาที ตัดช่วงเงียบหน้าเสียงออก ยอดคลื่นราว 0.8 mono ดีที่สุด เพราะเกมจัดซ้ายขวาและระยะเอง ใช้ MP3 ไม่ได้
- รายชื่อ ความดัง และระยะที่ได้ยินอยู่ใน `crates/game/src/audio/sound.rs` ไฟล์ที่ชื่อไม่อยู่ในรายการทำให้เกมไม่มีเสียงและ test ไม่ผ่าน
- เสียง 47 ชื่อมาจากไฟล์อัดบน OpenGameArt สัญญา CC0 1.0 ทั้งหมด ตัดและผสมด้วย `tools/blender/recordings.py -- โฟลเดอร์ที่แตกไฟล์แล้ว [ชื่อ ...]` ในสคริปต์มีตารางว่าเสียงไหนใช้ไฟล์ใด (ชุดต้นฉบับไม่ได้เก็บใน repo)
  - [Fantozzi's footsteps](https://opengameart.org/content/fantozzis-footsteps-grasssand-stone), [splash1 และ splash2](https://opengameart.org/content/water-splash-and-sand-footsteps), [Swishes](https://opengameart.org/content/swishes-sound-pack)
  - [100 CC0 SFX #2](https://opengameart.org/content/100-cc0-sfx-2), [80 CC0 RPG SFX](https://opengameart.org/content/80-cc0-rpg-sfx), [80 CC0 creature SFX](https://opengameart.org/content/80-cc0-creature-sfx) และ [#2](https://opengameart.org/content/80-cc0-creture-sfx-2) ของ rubberduck
  - [Monster sound effects pack](https://opengameart.org/content/monster-sound-effects-pack)
  - ชุดที่เพิ่ม 1 ม.ค. 2027: [42 snow and gravel footsteps](https://opengameart.org/content/42-snow-and-gravel-footsteps), [Tree chop/fall](https://opengameart.org/content/tree-chop-fall-thud), [Tree creaking](https://opengameart.org/content/tree-creaking), [Generic horn](https://opengameart.org/content/their-coming-generic-horn-sound), [Skippy Fish water sounds](https://opengameart.org/content/skippy-fish-water-sound-collection) (`swim.wav`), [7 eating crunches](https://opengameart.org/content/7-eating-crunches), [10 book page flips](https://opengameart.org/content/10-book-page-flips), [Blacksmith's hammer](https://opengameart.org/content/blacksmiths-hammer), [Bear growls](https://opengameart.org/content/bear-growls), [Dog snarl, grunt, grumble](https://opengameart.org/content/dog-snarl-grunt-grumble), [UI soundpack by m1chiboi](https://opengameart.org/content/ui-soundpack-by-m1chiboi-bleeps-and-clicks), [Seagulls](https://opengameart.org/content/solo-seagull-sound-effects)
- อีก 13 ชื่อ เช่น หัวใจเต้น บอสง้างโจมตี ระฆัง และเสียงเปลี่ยนเวลา ยังสังเคราะห์ด้วย `tools/blender/sounds.py`
- **ทั้งสองคำสั่งเขียนทับไฟล์** และ `sounds.py` ที่ไม่ใส่ชื่อจะทับเสียงอัดด้วย ให้ใส่เฉพาะชื่อที่อยากทำใหม่

## เสียงบรรยากาศ (`crates/game/assets/ambience`)

เสียง 14 ไฟล์ที่เล่นวนไม่จบ ชื่อไฟล์ต้องคงเดิม ความดังสูงสุดและเงื่อนไขว่าดังเมื่อไรอยู่ใน `crates/game/src/audio/ambience.rs`

- **ปลายไฟล์ต้องต่อกับต้นไฟล์ได้** และห้ามมีช่วงเงียบที่ปลาย มี test ตรวจ เกมเก็บเสียงที่คลายแล้วไว้ในหน่วยความจำ รวมกันต้องไม่เกิน 70 MB
- `surf`, `fire`, `stream`, `falls` เป็น mono เพราะเกมจัดทิศเอง ที่เหลือเป็น stereo
- ทำจากไฟล์ CC0 1.0 ด้วย `tools/blender/ambience.py -- โฟลเดอร์ที่แตกไฟล์แล้ว [ชื่อ ...]` ซึ่ง**เขียนทับไฟล์เดิม**
  - [Forest ambience](https://opengameart.org/content/forest-ambience), [Ambient bird sounds](https://opengameart.org/content/ambient-bird-sounds), [Crickets](https://opengameart.org/content/crickets-ambient-noise-loopable), [Beach ocean waves](https://opengameart.org/content/beach-ocean-waves), [Wind whoosh loop](https://opengameart.org/content/wind-whoosh-loop), [Rain loopable](https://opengameart.org/content/rain-loopable) (`rain` และ `falls`), [Rain, long thunder](https://opengameart.org/content/rain-long-thunder)
  - [Fire crackling](https://opengameart.org/content/fire-crackling), [Loopable dungeon ambience](https://opengameart.org/content/loopable-dungeon-ambience), [Dripping water loop](https://opengameart.org/content/dripping-water-loop), [Underwater or space engine rumble](https://opengameart.org/content/underwater-or-space-engine-rumble), [40 CC0 water, splash, slime SFX](https://opengameart.org/content/40-cc0-water-splash-slime-sfx) (`stream`), [4 atmospheric ghostly loops](https://opengameart.org/content/4-atmospheric-ghostly-loops)

## โมเดล

- FBX มี mesh น้ำหนักกระดูก กระดูก 20 ชิ้น และท่าทาง 10 ท่า ที่ 30 เฟรมต่อวินาที หน่วยเป็นเมตร
- **ห้ามเปลี่ยนชื่อ** กระดูก ท่า วัสดุ (ของพืช) และวัตถุ `ชื่อ_LOD0..2` (ของพืช) เพราะเกมหาด้วยชื่อ
- จำนวนสามเหลี่ยมเปลี่ยนได้ แต่ต้องไม่เกิน 65,535 จุดต่อโมเดล mesh สำหรับมองไกลถูกย่อให้เอง
- `motions.json` เก็บสิ่งที่ FBX เก็บไม่ได้: ท่าไหนวน และหนึ่งรอบเดินได้กี่เมตร
- สีของจุดใน FBX พืช: `tint` คือสีที่คูณกับลาย `wind` ช่องแดงคือระยะที่ลมพัด (เมตร) ช่องเขียวคือความเป็นใบไม้

## ลาย

- `_color` สี, `_rough` ความหยาบ, `_normal` ความนูน
- `skins/*_rough` ที่มืดกว่า 10% หมายถึงเรืองแสง
- `skins` ใช้ normal แบบ OpenGL ส่วน `materials` แบบ DirectX
- `foliage/*_color` มีรูปร่างใบอยู่ในช่องโปร่งใส
- `materials` ขนาด 512×512 ต้องต่อขอบได้ และ `_color` ต้องมีค่าเฉลี่ยเป็นสีเทากลาง (0.5 แบบ linear) เพราะเกมคูณลายกับสีของพื้นแต่ละแบบ
- ทุกลายใน `materials` ยกเว้น `chipped` มาจากภาพสแกนของ [ambientCG](https://ambientcg.com) สัญญา CC0 1.0: Ground080 `sand`, Grass004 `grass`, Ground023 `soil`, Rock030 `rock`, Planks039 `plank`, Bark014 `bark`, Metal064 `metal`, Fabric030 `cloth`, Bricks112B `masonry`, Leather014 `hide`, Rope001 `rope`, Ground037 `moss`, Snow005 `snow`, ThatchedRoof001A `thatch` แปลงด้วย `tools/blender/scans.py -- โฟลเดอร์ที่มีไฟล์ zip` (ไฟล์ zip ไม่ได้เก็บใน repo)
- ลายที่เหลือถอดจากไฟล์ที่บีบอัดแล้วในเกม จึงมีรอยบีบอัดเล็กน้อย

## มือ

`tools/hand.fbx` เป็นมือ**ซ้าย** เกมกลับด้านให้เป็นมือขวาเอง แก้ไฟล์เดียวจึงเปลี่ยนทั้งสองข้าง

- กระดูก 17 ชิ้น: `forearm`, `hand` และ `thumb`, `index`, `middle`, `ring`, `little` นิ้วละ 3 ข้อ (`thumb1`–`thumb3`)
- ท่า 11 ท่า: `idle grip swing punch aim shoot cradle hold take pinch throw` แบบเดียวกับ action ใน Blender ท่าในไฟล์ขยับแค่นิ้วและข้อมือ ส่วนทางที่แขนเคลื่อนอยู่ใน `crates/game/src/shapes/hands.rs`
- แขนต้องยาวต่อจากข้อมือไปถึงปลายแขนเสื้อ ไม่อย่างนั้นจะเห็นปลายที่ขาดตอนแทงหอก

## ป่าสน

ต้นสน หินมอส กอหญ้าแห้ง ลูพิน ขอนไม้ และลายของมันทำด้วย `tools/blender/forest.py` ถ้าไม่ใส่ชื่อ สคริปต์จะทำเฉพาะไฟล์ที่ยังไม่มี **ถ้าใส่ชื่อจะเขียนทับไฟล์นั้น**

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python-exit-code 1 --python tools/blender/forest.py -- pictures plants
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --python-exit-code 1 --python tools/blender/cook.py -- foliage plants
```

- `spruce_far` คือภาพต้นสนทั้งต้นที่ใช้มองไกล ถ้าแก้ลาย `spruce`, `spruce_hang` หรือทรงต้น ให้ทำใหม่ด้วย `forest.py -- pictures spruce_far`
- `tree` กับ `tall_tree` ของป่าเดิมยังอยู่ในไฟล์ แต่เกมไม่วาดแล้ว ปาล์ม `boulder` และ `crag` ใช้เฉพาะริมหาด

## หญ้า

`turf` (หญ้าที่ปูพื้นรอบตัวผู้เล่น), `grass` และ `dry_grass` เป็นใบจริงทีละใบ ทำด้วย `tools/blender/grass.py -- ชื่อ` ซึ่ง**เขียนทับไฟล์นั้น** แล้วตามด้วย `cook.py -- plants` สี `tint` ของ `turf` เป็นตัวคูณกับสีพื้น (0.5 = เท่าเดิม) ส่วนอีกสองอย่างเป็นสีจริง `turf` ถูกวาดหลายพันกอ จึงไม่ควรเกินราว 120 สามเหลี่ยมใน `LOD0`

## อาวุธแบบเดียวและของจากซากเรือ

`knife`, `club`, `machete`, `cutlass`, `bow`, `arrow`, `barrel` และ `chest` ใน `art/models/tools` มาจาก [Sketchfab](https://sketchfab.com) แปลงด้วย `tools/blender/sketchfab.py -- โฟลเดอร์ ชื่อ` (วางไฟล์ไว้ที่ `โฟลเดอร์/ชื่อ/*.glb`) ซึ่ง**เขียนทับไฟล์นั้น** ชุดที่ปั้นเองก่อนหน้านี้ยังสร้างกลับได้ด้วย `tools/blender/arms.py -- ชื่อ` ทั้งสองทางตามด้วย `cook.py -- skins ชื่อ` ด้ามชี้ขึ้นตาม +Z มือจับที่จุดกำเนิด คมหันไป -X สายธนูไม่อยู่ในโมเดล เพราะเกมวาดเองให้ตามมือ ถ้าเปลี่ยนรูปธนูต้องแก้ตำแหน่งปลายสายใน `Shapes::string` และใน `bow()` ของ `icons.py`

`whole_ship`, `rudder`, `sail` และ `engine` ใน `art/models/ship_parts` ปั้นด้วย `tools/blender/ship.py -- ชื่อ` ซึ่ง**เขียนทับไฟล์นั้น** ตามด้วย `cook.py -- props` ตำแหน่งตะเกียงและพวงมาลัยต้องตรงกับ `shapes/ship.rs` และ `HELM` ใน `cutscene/ending.rs`

`masked`, `shaman`, `chief` และ `frozen` (พวกหน้ากากและผู้เฝ้ายามน้ำแข็ง) ปั้นด้วย `tools/blender/tribe.py -- ชื่อ` ซึ่ง**เขียนทับ FBX และ PNG ของตัวนั้น** ตามด้วย `cook.py -- skins ชื่อ`

| ชื่อในเกม | โมเดลต้นฉบับ | ผู้สร้าง | สัญญา |
|---|---|---|---|
| `knife` | [Old Survival Knife](https://sketchfab.com/3d-models/42496f36f25841ecae7814713cfd4db6) | Vishal_R | CC BY 4.0 |
| `machete` | [Kukri knife](https://sketchfab.com/3d-models/1964c05fd5b9462791219c90fa2d24a0) | maxij174 | CC BY 4.0 |
| `club` | [Wooden club with spikes](https://sketchfab.com/3d-models/8eef6a0780de4405a301dbdbb67844ca) | windu101 | CC BY 4.0 |
| `bow` | [Wooden Bow Free](https://sketchfab.com/3d-models/a762abcffc27478caf19dfaac086485d) | Red_Ilya | CC BY 4.0 |
| `arrow` | [CC0 - Wooden Arrow](https://sketchfab.com/3d-models/cab3cc4e956e469db3b9e431110fbbcd) | plaggy | CC BY 4.0 (ตามหน้าเว็บ แม้ชื่อจะเขียน CC0) |
| `chest` | [Old wooden chest](https://sketchfab.com/3d-models/45f93c78e5174036801bfb535c139ac7) | Yury Misiyuk | CC BY 4.0 |
| `cutlass` | [Pirate Cutlass](https://sketchfab.com/3d-models/e360214e8ea04749b9363119ff63628e) | Stuffin3D.com | CC0 1.0 |
| `barrel` | [Old Wooden Barrel](https://sketchfab.com/3d-models/4a567f562a6e4d8eb5b22f6cdb1d1e2c) | Stuffin3D.com | CC0 1.0 |

ทุกชิ้นถูกแก้ขนาด จำนวนสามเหลี่ยม สี และลายย่อเหลือ 512 px **CC BY บังคับให้มีเครดิต** รายชื่อเดียวกันอยู่ในหน้า Credits ของเกม (`MODELS_BY` ใน `ui/menus.rs`) ถ้าเปลี่ยนโมเดลต้องแก้ทั้งสองที่

## สัตว์ป่า

กวาง หมูป่า แพะภูเขา หมี หมาป่า จระเข้ หมาจิ้งจอก และกระต่าย มาจากชุดโมเดลที่ผู้ใช้ให้มา ชุดนั้นเป็นรูปนิ่งเกือบทั้งหมด `tools/blender/wildlife.py` จัดให้ยืนตรง ใส่กระดูกชุดเดียวกับสัตว์ประหลาด และทำท่าทั้งหมด ฉลามกับเต่าปั้นเอง

## สิ่งก่อสร้าง ของบนพื้น และชิ้นส่วนเรือ

54 ไฟล์ใน `buildings`, `items`, `ship_parts` รวมกันเป็น `props.mesh` ไฟล์เดียว ใช้วาดของจริง ภาพตัวอย่างตอนวาง ของในมือ (หน้าไม้ คบไฟ) และหมุดนำทาง

- **ชื่อไฟล์ต้องคงเดิม** `_spent` คือสภาพที่ใช้ไปแล้ว มีเฉพาะ 5 อย่างที่มีไฟล์นี้ ในไฟล์มีกี่วัตถุก็ได้
- **จุดกำเนิด** ของสิ่งก่อสร้างคือกลางช่องที่ระดับพื้น ของในมือคือจุดที่มือจับ ด้านหน้าหันไปทาง +Y ของ Blender การชนใช้ขนาดในกติกาเกม ไม่ได้ใช้รูปโมเดล
- **วัสดุ** ชื่อคือลาย: `plain` (ไม่มีลาย) หรือชื่อลายใน `textures/materials` เช่น `plank`, `rock`, `metal`, `cloth`, `rope`, `hide` ต่อท้ายได้ด้วย `_worn_0.6` (สนิม ไหม้ หรือบิ่น 0–1) และ `_glow_2.0` (เรืองแสง) เช่น `metal_worn_0.6` ภาพที่ผูกกับวัสดุใน Blender มีไว้ดูเท่านั้น
- **สี** อยู่ใน color attribute ชื่อ `tint` ซึ่งคูณกับลาย ไม่มี = ขาว วัสดุที่มีลายต้องมี UV
- **ความเก่าของไฟล์ชุดแรก** อยู่ใน `wear.json` เพราะไฟล์ไม่ได้เก็บไว้ เลือกจากวัสดุและสี `tint` ที่ใกล้ที่สุด ชื่อวัสดุที่มี `_worn_` ชนะไฟล์นี้
- เกมทำให้ไม้และหินแต่ละชิ้นเข้มอ่อนต่างกันราว 18% เอง และก้อนหินที่เล็กกว่า 0.66 m ใช้ลาย `chipped`
- เห็นเฉพาะด้านหน้าของผิว แผ่นบางต้องมีความหนา ไม่มี mesh สำหรับมองไกล จึงไม่ควรละเอียดเกินไป
- **ตำแหน่งเปลวไฟ แสง และควัน** อยู่ในโค้ด `crates/game/src/shapes/buildings.rs` และ `hands.rs` ถ้าย้ายปล่องหรือหัวคบต้องแก้ตาม ผ้าของหมุด (`cloth` ใน `marker`) ปลิวเอง

ตัวเรือ ใบเรือที่กางบนเสา รัง ซากโบราณ และปะการังไม่มี FBX เพราะสร้างด้วยโค้ดทั้งหมด `sail.fbx` คือใบที่ยังม้วนอยู่

## อย่าสั่งโดยไม่ตั้งใจ

`unpack.py` เขียน FBX และลายใหม่จากไฟล์ในเกม ส่วน `build.py`, `flora.py` และ `materials.py` ปั้นใหม่จากศูนย์ `scans.py` เขียนทับลายพื้น 4 แบบ `player_hand.py` และ `wildlife.py` ทำมือและสัตว์ป่าใหม่จากไฟล์ที่ผู้ใช้ให้มา ทั้งหมดนี้ทับงานที่แก้ด้วยมือ ส่วน `blocks.py` เป็นตัวสร้างไฟล์ชุดแรกของสิ่งก่อสร้างและไม่จำเป็นแล้ว
