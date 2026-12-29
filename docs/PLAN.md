# Survivor: แผน v0.1

## เป้าหมาย

เปิดเกมแล้วยืนอยู่บนเกาะกลางทะเลที่สร้างจาก seed เดินสำรวจได้รอบเกาะในมุมมองบุคคลที่หนึ่ง

**อยู่ใน v0.1:** เกาะ, น้ำ, ท้องฟ้า/แสง, ผู้เล่น (เดิน วิ่ง กระโดด มองรอบตัว)
**ไม่อยู่ใน v0.1:** ต้นไม้, ไอเท็ม, inventory, ศัตรู, ว่ายน้ำ, ขุดดิน, save, เสียง, เมนู, multiplayer

## เครื่องเป้าหมายและงบ performance

วัดที่ preset ซึ่ง Auto เลือกให้เครื่องนั้น เครื่องอ้างอิงเดิม: i7-7700HQ (4C/8T), GTX 1050 4 GB, RAM 16 GB, Windows 10 ผลวัดล่าสุดและเครื่องที่ใช้อยู่ใน STATUS.md

| รายการ | งบ |
|---|---|
| Frame time ที่ 1080p, release | p95 ≤ 16.6 ms, p99 ≤ 25 ms |
| Fixed update (กติกา + การชน) | ≤ 2 ms ต่อ tick |
| Terrain ก่อน culling | ≤ 600k triangles (เดิม 500k ตอนเกาะกว้าง 1 km ตั้งแต่ M10 เกาะกว้าง 2 km) |
| โหลดโลกจนเดินได้ | ≤ 3 s |
| VRAM ของ terrain mesh | ≤ 80 MB |

ตัวเลขเหล่านี้เป็นเป้า ยังไม่ใช่ผลวัด เครื่องมี Intel HD 630 ด้วย ก่อนวัดทุกครั้งต้องดู log ว่าเกมเลือก GTX 1050

## Stack

| ส่วน | เลือก | เหตุผล |
|---|---|---|
| หน้าต่าง/input | winit 0.30 | มาตรฐานของ Rust บนทุก OS |
| Renderer | wgpu 30 | คุม pipeline เอง ทำงานบน Vulkan/DX12 ใช้ 30 แทน 31 เพราะ `egui-wgpu` ยังไม่รองรับ 31 |
| คณิตศาสตร์ | glam 0.33 | รุ่นเดียวกับที่ Parry/Rapier ใช้ |
| HUD | egui 0.38 | เพิ่มเมื่อเริ่มทำ HUD |
| Noise | fastnoise-lite 1.1 | มี FBm, ridged และ domain warp, ไม่มี dependency |
| Benchmark | criterion 0.8 | วัดเวลาสร้างโลก |

เพิ่ม library เมื่อมีงานที่ต้องใช้จริงเท่านั้น และอัปเกรด `wgpu`, `winit`, `egui` พร้อมกันเป็นงานแยก

## โครงสร้างโปรเจกต์

```text
survivor/
├── Cargo.toml              workspace, เวอร์ชัน dependency, build profiles
├── CLAUDE.md               กฎที่ทุก agent ต้องทำตาม
├── .claude/agents/
├── docs/                   PLAN.md (โลก/ภาพ), DESIGN.md (กติกาเกม)
├── scripts/check.ps1       fmt + clippy + test ในคำสั่งเดียว
└── crates/
    ├── worldgen/           Rust ล้วน ไม่รู้จัก renderer
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── config.rs       seed, ขนาดเกาะ, ค่า noise
    │   │   ├── heightmap.rs    สร้างและ sample ความสูง
    │   │   └── chunk_mesh.rs   vertices/normals/indices ต่อ LOD
    │   ├── tests/
    │   └── benches/
    ├── sim/                กติกาและ state ดู DESIGN.md
    └── game/
        └── src/
            ├── main.rs         เริ่ม event loop
            ├── cli.rs          ตัวเลือก command line
            ├── app.rs          หน้าต่างและ frame loop
            ├── session.rs      เกมที่กำลังเล่นโดยไม่มีหน้าต่าง: GameState, กล้องที่ตาผู้เล่น, กล้องบิน
            ├── clock.rs        แปลงเวลา frame เป็น fixed tick
            ├── input.rs        ปุ่มที่กดค้างและการกดที่รอ tick
            ├── camera.rs       กล้องและ frustum
            ├── collision.rs    ตอบคำถามการชนให้ sim
            ├── stats.rs        สรุป frame time ทุกวินาที
            └── render/
                ├── mod.rs      ลำดับ render pass
                ├── gpu.rs      device, queue, surface
                ├── terrain.rs, water.rs, sky.rs, shadow.rs, hud.rs
                ├── capture.rs  บันทึก frame เป็น BMP
                └── shaders/    WGSL ฝังในโปรแกรมด้วย `include_wgsl!`
```

`worldgen` และ `sim` compile และ test ได้โดยไม่ต้องแตะ GPU ส่วน `game` เพิ่มไฟล์ตาม milestone ที่ทำอยู่

ทิศทาง dependency: `game → sim` และ `game → worldgen` เท่านั้น renderer อ่าน `GameState` และ `GameEvent` แต่แก้ state ไม่ได้

## การตัดสินใจด้านเทคนิค

### เกาะ

- ขนาด 1024 × 1024 m, ความละเอียด 1 m, heightmap เดียว 1025 × 1025 (`f32`, ราว 4 MB) เป็นแหล่งข้อมูลความสูงเพียงแหล่งเดียวของ mesh, physics และน้ำ
- รูปทรง = FBm (เนินทั่วไป) + ridged noise (ภูเขา) × island mask ที่บิดขอบด้วย domain warp เพื่อให้ชายฝั่งไม่กลม
- ระดับน้ำอยู่ที่ `y = 0` และขอบแผนที่ทุกด้านต้องอยู่ใต้น้ำ
- สร้างแบบขนานเป็นแถว โดยผลต้องเท่ากันทุกบิตไม่ว่าจะใช้กี่ thread

### Terrain rendering

- แบ่ง 16 × 16 chunks, chunk ละ 64 m
- 4 LOD (64/32/16/8 quads ต่อด้าน) สร้างทั้งหมดตอนโหลด แล้ว CPU เลือก LOD และทำ frustum culling ต่อ chunk ทุก frame มีแค่ 256 chunks จึงไม่ต้องทำ GPU culling
- ระยะเริ่มต้น: LOD0 ถึง 128 m, LOD1 ถึง 256 m, LOD2 ถึง 512 m, ไกลกว่านั้น LOD3 วัดได้สูงสุด 416k triangles ก่อน culling (seed 1) และ 19 MB โดย vertex ละ 12 bytes (ลำดับ sample, ความสูง, normal) + `u16` index
- ปิดรอยต่อระหว่าง LOD ด้วย skirt ส่วน normal คำนวณจาก heightmap รวม จึงไม่เห็นตะเข็บระหว่าง chunk ระยะ LOD ต้องทำให้ chunk ที่ติดกันต่างกันไม่เกิน 1 ระดับ เพราะ skirt ปิดได้แค่นั้น
- รวม vertex ทุก chunk ไว้ใน buffer เดียว และใช้ index ร่วมกันต่อ LOD จึงวาดทั้งเกาะโดยไม่ต้องสลับ buffer หรือ pipeline สีทราย/หญ้า/หินเลือกใน shader จากความสูงและความชัน
- Depth แบบ reverse-Z (`Depth32Float`) เพื่อไม่ให้ภาพไกลกะพริบ

### การชน

- เริ่มจาก heightmap โดยตรง: `height_at` ให้ความสูงบนสามเหลี่ยมเดียวกับ mesh LOD0 และ `normal_at` ให้ความชัน เร็วพอสำหรับศัตรูทั้งฝูงและไม่ต้องใช้ physics engine
- เพิ่ม `parry3d` เมื่อมีสิ่งก่อสร้าง หิน หรือถ้ำให้ชน `worldgen` เตรียมข้อมูล heightfield ไว้แล้ว โดย reviewer เทียบกับ parry 0.31.1 ว่าสามเหลี่ยมตรงกัน

### ผู้เล่น

- Capsule สูง 1.8 m, เดิน 5 m/s, วิ่ง 8 m/s กติกาการเดินอยู่ใน `sim` และเรียกการชนผ่าน trait
- Simulation เดินที่ 64 Hz แบบคงที่ แล้วภาพ interpolate ระหว่างสอง tick ส่วนการหมุนกล้องอัปเดตทุก frame
- `game` แปลงปุ่มและเมาส์เป็น `sim::PlayerInput` จึงใส่ rebinding หรือ replay ภายหลังได้โดยไม่แก้กติกา
- การกดกระโดดต้องค้างไว้จน fixed tick ถัดไปอ่าน ไม่หายเมื่อ frame rate สูงกว่า 64
- กล้องอยู่สูงจากเท้า 1.65 m `Session` ไม่รู้จักหน้าต่าง test จึงขับด้วยเวลาและปุ่มที่ frame rate ใดก็ได้
- F1 สลับกล้องบิน (Space/Ctrl ขึ้นลง, Shift เร็ว) ระหว่างบินผู้เล่นยืนนิ่งแต่เวลาในเกมเดินต่อ `--pose X,Y,Z,YAW,PITCH` เริ่มในโหมดบิน ใช้คู่กับ `--capture`, `--no-vsync`, `--fullscreen`, `--seed`
- ตำแหน่งเรือและบอสใน `session.rs` เป็นค่าชั่วคราวจนกว่าจะมีโซน
- v0.1 ยังว่ายน้ำไม่ได้: เดินได้ถึงพื้นที่ต่ำกว่าระดับทะเลเฉลี่ย 1.2 m ไม่ว่าน้ำขึ้นหรือลง (ถ้าผูกกับน้ำขึ้นลง ผู้เล่นจะติดอยู่หลังแอ่งใต้น้ำ) ตอนน้ำขึ้นสุดน้ำจึงท่วมหัวได้

### น้ำและท้องฟ้า

- ผิวน้ำเป็น plane เดียวยาวเลยขอบเกาะไปถึงหมอก คลื่นขยับด้วย normal ใน shader
- ส่ง heightmap เป็น texture ให้ shader น้ำ ใช้คำนวณความลึก สี และฟองชายฝั่ง โดยไม่ต้องเพิ่ม depth prepass
- Directional light + cascaded shadows จำกัดระยะ, distance fog และท้องฟ้าไล่สีตามเวลาใน shader

### โมเดล พืช และแสงไฟ (M6)

- **รูปทรงพื้นฐาน:** `models.rs` มีรูปทรง 9 แบบ `shapes/` ประกอบเป็นเรือ สิ่งก่อสร้าง และของในรัง วาดแบบ instancing
- **พืช:** ต้นไม้และหินมาจาก `GameState::nodes` 3 ระดับรายละเอียด หญ้าและเฟิร์นเป็นของตกแต่ง กระจายตอนโหลดใน `meadow.rs` เป็นช่อง 16 m วาดเฉพาะช่องใกล้กล้อง และหายไปใต้สิ่งก่อสร้าง
- **แสงไฟ:** โคมที่ใกล้ที่สุด 8 ดวง มีสีและระยะของตัวเอง ศัตรูใกล้กล้อง 12 ตัวบังแสงโคมเป็นเงานุ่มแบบคำนวณจากทรงกลม ไม่ใช่ shadow map ของโคม รั้วและต้นไม้จึงไม่ทอดเงาจากคบไฟ
- **Quality:** เพิ่ม `plants` (Few/Some/Many/Lush) และ `surfaces` (Plain/Detailed)

### Asset จาก Blender (M7)

- **ที่มา:** script ใน `tools/blender/` ปั้นสัตว์ บอส และมือ ใส่กระดูก ทำท่าทาง 10 แบบ และ bake ลาย ไม่มีไฟล์ที่ดาวน์โหลดมา ผลลัพธ์อยู่ใน `crates/game/assets/` (30 MB) และฝังในโปรแกรม ไฟล์ `.blend` สำหรับเปิดดูถูกเขียนที่ `target/blender/`
- **`*.model`:** mesh ใกล้และไกล กระดูก และท่าทาง อ่านใน `figures.rs` คิดท่าบน CPU แล้วส่งเมทริกซ์ให้ `figure.wgsl`
- **`flora.mesh` (M8):** พืช หิน และแร่ 25 แบบ แบบละ 3 ระดับรายละเอียด อ่านใน `flora.rs` ใบไม้เป็นภาพโปร่งใน `foliage.tex` (9 ภาพ render จากใบที่ปั้น) รอยฟันและการล้มคิดใน `plant_form.wgsl` ซึ่งภาพและเงาใช้ร่วมกัน เวลาและทิศที่ล้มอยู่ใน `felling.rs` เป็นภาพอย่างเดียว กติกาไม่รู้จัก
- **หญ้าทีละใบ (M9):** `turf.rs` และ `turf.wgsl` ไม่มีข้อมูลต่อกอเก็บไว้เลย shader คิดตำแหน่งจากเลข instance เป็นลายกระเบื้อง 5 m × 20 ช่องที่วนรอบกล้อง ความสูงอ่านจาก texture `heights` สีและที่ว่างมาจาก `ground.wgsl` ซึ่งใช้ร่วมกับพื้น จึงกลืนกันเมื่อหญ้าจางหาย ระยะ 11/18/30/45 m ตาม preset ช่องที่มีสิ่งก่อสร้างหรือเรืออยู่ใน texture หนึ่ง texel ต่อช่อง
- **ปั้นสด (M9):** `flora.py` เขียนเป็น generator ถ้าเปิดโดยไม่มี `--background` จะปั้นทีละขั้นในหน้าต่าง (`studio.py`) ผลลัพธ์เหมือนกันทั้งสองแบบ
- **เครื่องมือ (M8):** ขวาน อีเต้อ หอก ค้อน อย่างละ 3 ชั้น เป็น `*.model` ลาย 512 px รวม 4 ชิ้นต่อหนึ่งชั้นของ `skins.tex` คบไฟและหน้าไม้ยังเป็นรูปทรงประกอบใน `shapes/hands.rs`
- **`*.tex`:** BC3 (สีและความหยาบ) กับ BC5 (normal) ต้องการ `TEXTURE_COMPRESSION_BC` ซึ่งการ์ดจอ desktop มีอยู่แล้ว อ่านใน `render/textures.rs` วัสดุทั้งหมดติดแบบ triplanar จึงไม่ต้องมี UV
- **`ui.grey`:** ลายกระดาษ ไม้ หนัง และทองเหลืองของ HUD และเมนู ใช้ใน `ui/skin.rs`
- **รัง:** `burrows.rs` สร้าง mesh จากผังใน `sim` ตอนโหลด `render/lairs.rs` วาดเฉพาะรังที่ผู้เล่นอยู่ แล้วไม่วาดเกาะ

สร้างใหม่ (ใช้ Blender 5.2):

```powershell
blender --background --python-exit-code 1 --python tools/blender/build.py
blender --background --python-exit-code 1 --python tools/blender/materials.py
blender --background --factory-startup --python-exit-code 1 --python tools/blender/flora.py
```

### Build profiles

- `dev`: โค้ดเรา `opt-level = 1`, dependency `opt-level = 3`
- `release`: thin LTO, `codegen-units = 1`
- `profiling`: สืบทอดจาก release + debug symbols

## Milestones

แต่ละขั้นต้องผ่านเงื่อนไขและ review ก่อนเริ่มขั้นถัดไป

| ขั้น | งาน | ผู้สร้าง | ผ่านเมื่อ |
|---|---|---|---|
| M0 | workspace, profiles, `check.ps1`, หน้าต่างเปล่า | `graphics-engineer` | `check.ps1` ผ่าน, เปิดหน้าต่างได้, log แสดง GTX 1050 |
| M1 | heightmap + chunk mesh + benchmark | `worldgen-engineer` | test ผ่าน: seed เดิมได้ผลเดิม, ขอบอยู่ใต้น้ำ, ขอบ chunk ตรงกัน, ไม่มี NaN |
| M2 | แสดงเกาะ, LOD, กล้องบินชั่วคราว | `graphics-engineer` | ไม่เห็นรอยแยก, ไม่มี validation error, triangles อยู่ในงบ |
| M3 | ผู้เล่นบุคคลที่หนึ่ง | `graphics-engineer` | เดินขึ้นลงเนินไม่สั่น, ไม่ทะลุพื้น, ความเร็วเท่ากันที่ 30 และ 144 FPS |
| M4 | น้ำ, ท้องฟ้า, เงา, หมอก | `graphics-engineer` | เห็นแนวชายฝั่งชัด, ไม่เห็นขอบ plane น้ำ |
| M6 | ภาพและ HUD ตามภาพตัวอย่างของผู้ใช้: รูปทรงโค้งพร้อมลายวัสดุ, พืช, มือและเครื่องมือ, เมฆ, แสงไฟมีสี, HUD กระดาษ/ทองเหลือง/ไม้ | session หลัก | ทุก `--scene` ถ่ายภาพแล้วไม่มีชิ้นส่วนผิดที่, ทุก preset อยู่ในงบ |
| M7 | โมเดลมีกระดูกและท่าทางจาก Blender, ลายวัสดุจริง, แสงแบบ GGX, ฉากในรัง, UI ลายไม้ หนัง กระดาษ | session หลัก | test โมเดล ลาย และรังผ่าน, ดูภาพทุก `--scene` แล้ว, เทียบเวลาก่อนและหลัง |
| M8 | พืช หิน แร่ และเครื่องมือจาก Blender, รอยฟัน ต้นไม้ล้ม เศษกระเด็น | session หลัก | test mesh และการล้มผ่าน, ดูภาพฉาก `chop` `fell` `felled` `mine` `iron-ore` `coal-ore` `forest` แล้ว, เทียบเวลาก่อนและหลัง |
| M9 | ทุ่งหญ้าทีละใบ, ต้นไม้มีกิ่งและใบเป็นช่อ, ดอกไม้ หญ้าสูง ชบา, ลายเปลือกไม้ หิน พื้นป่าใหม่, Blender ปั้นสดให้ดู | session หลัก | test ลายกระเบื้องและ mesh ผ่าน, ดูภาพฉากป่า ชายหาด แร่ มุมสูง และ Low แล้ว, เทียบเวลาก่อนและหลัง |
| M10 | เกาะใหญ่ 2×2 km: แม่น้ำ น้ำตก ป่าดิบชื้น ยอดเขาหิมะ | session หลัก | test แม่น้ำไหลลงและไม่ล้นตลิ่งผ่าน, บอตเล่นจบ 18 เกาะแรก, ดูภาพฉาก `river` `waterfall` `peak` และมุมสูงแล้ว, เทียบเวลาก่อนและหลัง |
| M11 | แสงแบบกล้อง: วาดโลกลงภาพ HDR, bloom, ลำแสง, เงาสะท้อนในเลนส์, ดาว ทางช้างเผือก ดวงจันทร์ | session หลัก | test shader ผ่าน, ดูภาพเช้า เย็น กลางคืน กองไฟ ถ้ำ และ Low แล้ว, เทียบเวลาก่อนและหลัง |
| M12 | ทะเลใส: ปะการัง สาหร่าย ฝูงปลา ลายแสงใต้น้ำ มองขึ้นเห็นฟ้าผ่านผิวน้ำ | session หลัก | test mesh และพืชผ่าน, ดูภาพฉาก `reef` `sunken-ship` `shark` และชายฝั่งจากด้านบนแล้ว, เทียบเวลาก่อนและหลัง |
| M5 | วัดและปรับ performance | `perf-auditor` วัด, ผู้สร้างแก้ | ทุกงบในตารางผ่านบนเส้นทางกล้องที่กำหนดตายตัว |

ตั้งแต่ M2 ไฟล์ใน `game` ทับกันมากจึงทำทีละงาน ส่วน S1–S4 ใน DESIGN.md อยู่ใน `sim` จึงทำขนานกับ M2 และ M4 ได้ แต่ S1 ต้องเสร็จก่อน M3

## Agents

| Agent | Model | Effort | หน้าที่ | แก้โค้ด |
|---|---|---|---|---|
| `worldgen-engineer` | Sonnet | medium | algorithm ล้วนใน `crates/worldgen` มี test ชี้ถูกผิดได้ชัด | ได้ |
| `graphics-engineer` | Opus | high | `crates/game`: wgpu, shader, กล้อง, input, HUD ซึ่งผิดแล้วหาสาเหตุยาก | ได้ |
| `code-reviewer` | Opus | high | หาบั๊กและจุดที่ผิดโครงสร้าง โดยเริ่มจาก context ใหม่ | ไม่ |
| `perf-auditor` | Sonnet | medium | วัดตามขั้นตอนและเทียบกับงบ | ไม่ |

รอบการทำงาน: ผู้สร้าง → `check.ps1` → `code-reviewer` → ผู้สร้างแก้ → session หลักรันเกมดูจริง
ใช้ script แทน agent สำหรับ fmt/clippy/test เพราะผลแน่นอนกว่าและไม่เปลือง token

## ทางต่อยอดที่เผื่อไว้

| ของที่จะเพิ่ม | จุดที่ต่อ |
|---|---|
| เกาะใหญ่ขึ้นหรือหลายเกาะ | chunk เป็นหน่วยของ mesh อยู่แล้ว เพิ่มการโหลดตามระยะ |
| Save | เก็บ seed + เวอร์ชัน generator + สิ่งที่ผู้เล่นเปลี่ยน ไม่เก็บทั้งโลก |
| ขุดหรือปรับพื้น | แก้ heightmap แล้วสร้างใหม่เฉพาะ chunk นั้น |

ข้อจำกัดที่ต้องรู้: heightmap ทำถ้ำหรือชะง่อนผาไม่ได้ ถ้าต้องการขุดอุโมงค์อิสระหรือมีถ้ำในตัวโลก ต้องเปลี่ยนไปใช้ voxel ถ้ำน้ำขึ้นน้ำลงใน DESIGN.md ใช้โมเดลหินครอบแทน

## ความเสี่ยง

| ความเสี่ยง | วิธีรับมือ |
|---|---|
| เขียน wgpu API ผิดรุ่น (เปลี่ยนทุกไตรมาส) | กฎใน CLAUDE.md: เช็กจาก source รุ่นที่ล็อกไว้ก่อนใช้ |
| ต้องเขียนเงา, animation, เสียง และโหลดโมเดลเอง | ทำทีละส่วนเมื่อ milestone ต้องใช้ และทดสอบกติกาใน `sim` ไปก่อนด้วยรูปทรงง่าย ๆ |
| GTX 1050 ไม่ไหวกับเงา | วัดตั้งแต่ M2 และปรับจำนวน cascade กับระยะเงาตามผล |
| เห็นจังหวะเปลี่ยน LOD | ใช้ระยะเข้า/ออกต่างกัน แล้วค่อยเพิ่ม dither ถ้ายังเห็น |
