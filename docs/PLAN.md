# Survivor: แผน v0.1

## เป้าหมาย

เปิดเกมแล้วยืนอยู่บนเกาะกลางทะเลที่สร้างจาก seed เดินสำรวจได้รอบเกาะในมุมมองบุคคลที่หนึ่ง

**อยู่ใน v0.1:** เกาะ, น้ำ, ท้องฟ้า/แสง, ผู้เล่น (เดิน วิ่ง กระโดด มองรอบตัว)
**ไม่อยู่ใน v0.1:** ต้นไม้, ไอเท็ม, inventory, ศัตรู, ว่ายน้ำ, ขุดดิน, save, เสียง, เมนู, multiplayer

## เครื่องเป้าหมายและงบ performance

วัดบนเครื่องพัฒนา: i7-7700HQ (4C/8T), GTX 1050 4 GB, RAM 16 GB, Windows 10

| รายการ | งบ |
|---|---|
| Frame time ที่ 1080p, release | p95 ≤ 16.6 ms, p99 ≤ 25 ms |
| ระบบใน `FixedUpdate` รวม physics | ≤ 2 ms ต่อ tick |
| Terrain ก่อน culling | ≤ 500k triangles |
| โหลดโลกจนเดินได้ | ≤ 3 s |
| VRAM ของ terrain mesh | ≤ 80 MB |

ตัวเลขเหล่านี้เป็นเป้า ยังไม่ใช่ผลวัด เครื่องมี Intel HD 630 ด้วย ก่อนวัดทุกครั้งต้องดู log ว่าเกมเลือก GTX 1050

## Stack

| ส่วน | เลือก | เหตุผล |
|---|---|---|
| Engine | Bevy 0.20.1 | ECS รันระบบแบบขนาน, มี GPU culling, atmosphere และ LOD ในตัว |
| Physics | Avian 0.8 | รองรับ Bevy 0.20, มี heightfield และ `MoveAndSlide` สำหรับตัวละคร |
| Noise | fastnoise-lite 1.1 | มี FBm, ridged และ domain warp, ไม่มี dependency |
| Benchmark | criterion 0.8 | วัดเวลาสร้างโลก |

ยังไม่ใส่ library สำหรับ input, inspector หรือ asset loading จนกว่าจะมีงานที่ต้องใช้จริง
Bevy มี breaking change แทบทุกรุ่น จึงล็อกเวอร์ชันไว้ และอัปเกรดเป็นงานแยกเมื่อ Avian รองรับแล้วเท่านั้น

## โครงสร้างโปรเจกต์

```text
survivor/
├── Cargo.toml              workspace, เวอร์ชัน dependency, build profiles
├── CLAUDE.md               กฎที่ทุก agent ต้องทำตาม
├── .claude/agents/
├── docs/PLAN.md
├── assets/shaders/         terrain และ water
├── scripts/check.ps1       fmt + clippy + test ในคำสั่งเดียว
└── crates/
    ├── worldgen/           Rust ล้วน ไม่รู้จัก Bevy
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── config.rs       seed, ขนาดเกาะ, ค่า noise
    │   │   ├── heightmap.rs    สร้างและ sample ความสูง
    │   │   └── chunk_mesh.rs   vertices/normals/indices ต่อ LOD
    │   ├── tests/
    │   └── benches/
    └── game/
        └── src/
            ├── main.rs         เปิด App อย่างเดียว
            ├── lib.rs          GamePlugin รวมทุก plugin
            ├── state.rs        Loading → Playing
            ├── world/          terrain.rs, water.rs, sky.rs
            ├── player/         input.rs, movement.rs, camera.rs
            └── debug.rs        FPS, frame time, ค่าวัดต่าง ๆ
```

เริ่มที่ 2 crates เพราะเส้นแบ่งนี้ให้ผลจริง: `worldgen` compile และ test ได้โดยไม่ต้องรอ Bevy
ระบบใหม่ในอนาคต (inventory, crafting, AI) เริ่มเป็นโฟลเดอร์ + plugin ใน `game` แล้วแยก crate เมื่อ incremental build ช้าจนรบกวนงาน

ทิศทาง dependency: `game → worldgen` เท่านั้น ส่วน `player` และ `world` คุยกันผ่าน physics, component และ resource โดยไม่เรียก system ของกันและกัน

## การตัดสินใจด้านเทคนิค

### เกาะ

- ขนาด 1024 × 1024 m, ความละเอียด 1 m, heightmap เดียว 1025 × 1025 (`f32`, ราว 4 MB) เป็นแหล่งข้อมูลความสูงเพียงแหล่งเดียวของ mesh, physics และน้ำ
- รูปทรง = FBm (เนินทั่วไป) + ridged noise (ภูเขา) × island mask ที่บิดขอบด้วย domain warp เพื่อให้ชายฝั่งไม่กลม
- ระดับน้ำอยู่ที่ `y = 0` และขอบแผนที่ทุกด้านต้องอยู่ใต้น้ำ
- สร้างแบบขนานเป็นแถว โดยผลต้องเท่ากันทุกบิตไม่ว่าจะใช้กี่ thread

### Terrain rendering

- แบ่ง 16 × 16 chunks, chunk ละ 64 m
- 4 LOD (64/32/16/8 quads ต่อด้าน) สร้างทั้งหมดตอนโหลด แล้วสลับด้วย `VisibilityRange` ที่มากับ Bevy จึงไม่มีการสร้าง mesh ระหว่างเล่น
- ระยะเริ่มต้น: LOD0 ถึง 128 m, LOD1 ถึง 256 m, LOD2 ถึง 512 m, ไกลกว่านั้น LOD3 ประเมินไว้ราว 400k triangles ก่อน culling และราว 50 MB สำหรับ position + normal + `u16` index
- ปิดรอยต่อระหว่าง LOD ด้วย skirt ส่วน normal คำนวณจาก heightmap รวม จึงไม่เห็นตะเข็บระหว่าง chunk
- ทุก chunk ใช้ material เดียวกันเพื่อให้ batch ได้ สีทราย/หญ้า/หินเลือกใน shader จากความสูงและความชัน
- Mesh ใช้ `RenderAssetUsages::RENDER_WORLD` เพื่อไม่เก็บสำเนาใน RAM และต้องใส่ `Aabb` ให้ culling ทำงานถูก

### Physics

- หนึ่ง heightfield collider ต่อ chunk จากข้อมูลความละเอียดเต็ม สร้างครบตอนโหลด จึงไม่มีจังหวะที่พื้นยังไม่มา
- Avian รับ `heights[x][z]` ต้องมี test เทียบความสูงจาก raycast กับ mesh LOD0 รวมจุดกลาง quad เพื่อจับทั้งแกนสลับและเส้นทแยงที่ไม่ตรงกัน

### ผู้เล่น

- Kinematic capsule + `MoveAndSlide` สูง 1.8 m, เดิน 5 m/s, วิ่ง 8 m/s
- เดินที่ 64 Hz ใน `FixedUpdate` และ interpolate ตำแหน่งตอน render ส่วนการหมุนกล้องอัปเดตทุก frame
- `input.rs` เขียนลง component `PlayerIntent` และ `movement.rs` อ่านจากตรงนั้นอย่างเดียว จึงใส่ rebinding, AI, replay หรือ network ภายหลังได้โดยไม่แก้ movement
- การกดกระโดดต้องค้างไว้จน fixed tick ถัดไปอ่าน ไม่หายเมื่อ frame rate สูงกว่า 64
- v0.1 ยังว่ายน้ำไม่ได้: เดินลุยน้ำตื้นได้และถูกกันไม่ให้ลงน้ำลึก

### น้ำและท้องฟ้า

- ผิวน้ำเป็น plane เดียวยาวเลยขอบเกาะไปถึงหมอก คลื่นขยับด้วย normal ใน shader
- ส่ง heightmap เป็น texture ให้ shader น้ำ ใช้คำนวณความลึก สี และฟองชายฝั่ง โดยไม่ต้องเพิ่ม depth prepass
- Directional light + cascaded shadows จำกัดระยะ, distance fog และ atmosphere ของ Bevy ถ้า atmosphere เกินงบให้เปลี่ยนเป็นสีพื้น + fog

### Build profiles

- `dev`: โค้ดเรา `opt-level = 1`, dependency `opt-level = 3`
- `release`: thin LTO, `codegen-units = 1`
- `profiling`: สืบทอดจาก release + debug symbols
- เปิดเฉพาะ feature `3d` ของ Bevy ส่วนเครื่องมือ debug อยู่หลัง feature `dev`

## Milestones

แต่ละขั้นต้องผ่านเงื่อนไขและ review ก่อนเริ่มขั้นถัดไป

| ขั้น | งาน | ผู้สร้าง | ผ่านเมื่อ |
|---|---|---|---|
| M0 | workspace, profiles, `check.ps1`, หน้าต่างเปล่า | `bevy-engineer` | `check.ps1` ผ่าน, เปิดหน้าต่างได้, log แสดง GTX 1050 |
| M1 | heightmap + chunk mesh + benchmark | `worldgen-engineer` | test ผ่าน: seed เดิมได้ผลเดิม, ขอบอยู่ใต้น้ำ, ขอบ chunk ตรงกัน, ไม่มี NaN |
| M2 | แสดงเกาะ, LOD, collider, กล้องบินชั่วคราว | `bevy-engineer` | ไม่เห็นรอยแยก, collider ตรงกับ mesh, triangles อยู่ในงบ |
| M3 | ผู้เล่นบุคคลที่หนึ่ง | `bevy-engineer` | เดินขึ้นลงเนินไม่สั่น, ไม่ทะลุพื้น, ความเร็วเท่ากันที่ 30 และ 144 FPS |
| M4 | น้ำ, ท้องฟ้า, เงา, หมอก | `bevy-engineer` | เห็นแนวชายฝั่งชัด, ไม่เห็นขอบ plane น้ำ |
| M5 | วัดและปรับ performance | `perf-auditor` วัด, ผู้สร้างแก้ | ทุกงบในตารางผ่านบนเส้นทางกล้องที่กำหนดตายตัว |

M0 กับ M1 ทำต่อกัน ตั้งแต่ M2 ไฟล์ทับกันมากจึงทำทีละงาน

## Agents

| Agent | Model | Effort | หน้าที่ | แก้โค้ด |
|---|---|---|---|---|
| `worldgen-engineer` | Sonnet | medium | algorithm ล้วนใน `crates/worldgen` มี test ชี้ถูกผิดได้ชัด | ได้ |
| `bevy-engineer` | Opus | high | rendering, shader, physics, player ซึ่ง API เปลี่ยนบ่อยและบั๊กหายาก | ได้ |
| `code-reviewer` | Opus | high | หาบั๊กและจุดที่ผิดโครงสร้าง โดยเริ่มจาก context ใหม่ | ไม่ |
| `perf-auditor` | Sonnet | medium | วัดตามขั้นตอนและเทียบกับงบ | ไม่ |

รอบการทำงาน: ผู้สร้าง → `check.ps1` → `code-reviewer` → ผู้สร้างแก้ → session หลักรันเกมดูจริง
ใช้ script แทน agent สำหรับ fmt/clippy/test เพราะผลแน่นอนกว่าและไม่เปลือง token

## ทางต่อยอดที่เผื่อไว้

| ของที่จะเพิ่ม | จุดที่ต่อ |
|---|---|
| ต้นไม้ หิน หญ้า | ฟังก์ชันวางตำแหน่งจาก seed ใน `worldgen`, วาดแบบ instancing ต่อ chunk |
| เกาะใหญ่ขึ้นหรือหลายเกาะ | chunk เป็นหน่วยของ mesh และ collider อยู่แล้ว เพิ่มการโหลดตามระยะ |
| Save | เก็บ seed + เวอร์ชัน generator + สิ่งที่ผู้เล่นเปลี่ยน ไม่เก็บทั้งโลก |
| ขุดหรือปรับพื้น | แก้ heightmap แล้วสร้างใหม่เฉพาะ chunk นั้น |

ข้อจำกัดที่ต้องรู้: heightmap ทำถ้ำหรือชะง่อนผาไม่ได้ ถ้าต้องการขุดอุโมงค์อิสระหรือมีถ้ำในตัวโลก ต้องเปลี่ยนไปใช้ voxel ซึ่งกระทบ M1 และ M2 โดยตรง จึงควรตัดสินใจก่อนเริ่ม M1

## ความเสี่ยง

| ความเสี่ยง | วิธีรับมือ |
|---|---|
| Agent เขียน Bevy API รุ่นเก่า (0.20 เปลี่ยน shader เป็น WESL และแก้ observer) | กฎใน CLAUDE.md: เช็กจาก source ที่ล็อกไว้ก่อนใช้ |
| GTX 1050 ไม่ไหวกับเงา + atmosphere | วัดตั้งแต่ M2 และปรับ cascade, ระยะเงา, atmosphere ตามผล |
| LOD crossfade เห็นการเปลี่ยนชัด | ปรับช่วงซ้อนของ `VisibilityRange` ก่อนคิดทำระบบ LOD เอง |
