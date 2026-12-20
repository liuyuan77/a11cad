# a11cad 对象模型清单（对照 AutoCAD VBA / ActiveX）

> 目的：把 AutoCAD VBA/ActiveX 公开对象模型的对象、方法、属性逐一列成清单，
> 并按 **a11cad 自己的结构定义**给出命名映射与实现状态。
> 合规边界：对象名 / 方法名 / 属性名属于公开的功能性事实，本清单只记录这些
> 名称与层次关系；a11cad 的结构体、方法签名与实现全部自行设计，不接触任何
> 受版权保护的实现表达，符合 Clean Room / MIT 路线。

---

## 0. 结构约定（a11cad 新定义）

按你的定义，a11cad 的对象树**没有 Application 顶层**，四层结构如下：

```
plans（顶层集合；其 id 即版本）
 └── plan（单个图纸 / 方案）
      └── block（块；原 ModelSpace，2D 图元容器）
           └── element（元素）
                ├── point   点
                ├── line    线
                ├── circle  圆
                ├── arc     圆弧
                └── …（其他元素）
```

关键决策：

| 决策 | a11cad 新名 | AutoCAD VBA 原名 | 理由 |
|---|---|---|---|
| 去掉应用根 | （无） | `Application` | CAD 程序本身不需要作为对象暴露；工具链直接面向图纸集合 |
| 顶层集合 | `plans` | `Documents` | 一组图纸/方案；**其 id 即版本** |
| 单个图纸 | `plan` | `Document` | 一个方案 = 一张图纸 |
| 图元容器 | `block` | `ModelSpace` / `Block` | AutoCAD 中 `ModelSpace` 本身就是名为 `*MODEL_SPACE` 的块；2D 场景统一按块处理 |
| 图元 | `element` | `Entity` | 点、线、圆、圆弧等几何元素 |

> **关于"id 即版本"**：a11-id 的 `Id` 由 kind(14 位) + 时间戳(48 位) 打包而成，
> 时间位天然可作版本序号。本清单按你的约定把顶层 `plans` 的 id 记作版本标识；
> 该 id 是"集合本身的版本"还是"每个 plan 的版本"，见 §6 待确认项。

> **当前代码状态**：现有 `objects` 模块仍是旧命名
> （`Application / Documents / DocumentRef / ModelSpaceRef / EntityRef`），
> 本清单只确定目标结构与命名，**未改动代码**。改名重构待你确认后执行。

### 核心语义：对象只有 `new` / `del` 两个方法

这是 a11cad 对象模型最根本的约束，优先级高于下文的 VBA 方法清单：

- **对象不可变，没有 `modify`（原地修改）**。任何对象对外只有两个变更方法：
  - `new` —— 新建，分配一个带时间戳的 `Id`（即版本号），对象进入对应文档；
  - `del` —— 删除，把对象从文档中移出。
- **"修改" = `del` + `new`**：用户感知的一次修改，实现为两步——
  **老版本 `del` 后进入 undo 队列**（保留历史，不真正销毁），
  **新版本 `new` 后进入对应的文档**（plan / block）。
- **id 带时间，即可理解为版本号**：每个版本的 `Id` 内含 48 位时间戳，
  同一逻辑对象的多次修改形成一条版本链（v1@T1 → v2@T2 → …），
  当前版本在文档里，历史版本进 undo 队列。
- **undo / redo 是 plan（文档）级别的，不含 block**：每个 `plan` 持有**自己的**
  undo 队列与 redo 队列；`block` 及其下的 `element` 都没有队列。
  - `undo`：把 plan 的 undo 队列里最近一个老版本取回文档，当前版本移入 redo 队列；
  - `redo`：把 redo 队列里最近一个版本重新放回文档，当前版本移入 undo 队列。
  - 队列里的每个条目记的是"一次 del+new 变更"的逆操作（对象 + 它所在的 block + 位置）。
- **对 VBA 方法清单的影响**：下文列出的 VBA 通用方法（`Move` / `Copy` / `Rotate` /
  `ScaleEntity` / `Update` 等）在 a11cad **不实现为对象方法**；它们对应的效果
  一律表达为"对目标对象 `del` + 用新数据 `new`"。VBA 的属性赋值同理。

> 当前代码里的 `EntityRef.modify()` / `DocumentManager.replace_entity()` 是
> 原地替换，与这条语义冲突，属于待改造项（见 §4、§6）。

### kind 分配（与 A11 段隔离）

所有对象的 `Id` 都由 `a11-id` 的 `IdKind`（14 位）承载。为避免与 A11 的业务 kind 撞号，
采用**高位隔离段**：A11 段 `0x0000~0x0013` 逐值保持原样，a11cad 只用 `0x1000` 起的高位段。
A11 未来按"不得跳号"规则从 `0x0014` 往后分配，永不进入 a11cad 段。

| 对象 | 方法名（Rust 枚举） | kind 值 | 十进制 | 说明 |
|---|---|---|---|---|
| `plans` | `Plans` | `0x1000` | 4096 | 顶层集合，**其 id 即版本** |
| `plan` | `Plan` | `0x1001` | 4097 | 单张图纸；文档 id 已用此 kind |
| `block` | `Block` | `0x1002` | 4098 | 图元容器（原 ModelSpace） |
| `point` | `Point` | `0x1003` | 4099 | 点元素 |
| `line` | `Line` | `0x1004` | 4100 | 线元素 |
| `circle` | `Circle` | `0x1005` | 4101 | 圆元素 |
| `arc` | `Arc` | `0x1006` | 4102 | 圆弧元素 |
| （预留） | — | `0x1007~0x3FFE` | — | 后续元素 / 对象，按序分配 |
| （保留） | — | `0x3FFF` | 16383 | 非法 / 通配哨兵，永不分配 |

补充约定：

- `IdKind::is_cad()` 判断是否在 a11cad 段；`is_element()` 判断是否为四种元素；
- 两段各自**段内连续**（`a11-id` 的 `test_no_gaps` 按段守护），段间空洞是刻意隔离；
- 元素"只有 `new`/`del`"的语义与 kind 无关：同一元素每次 `new` 分配一个新版本 id，
  但 kind 仍是该元素类型（如线的每个版本都是 `Line`），因此按 kind 可统计类型、按时间位区分版本；
- 其余 VBA 元素（多段线、椭圆、样条、文字、填充、标注、块引用等）尚未实现，
  将来按 `0x1007` 起依次分配，不占用已发号。

---

## 0.5 元素的统一几何表示：六参数行向量矩阵

> 来源：2026-12-20 的设计讨论 + 独立验证项目 `E:\source\shape-matrix`（纯 std，无依赖）。
> 结论：**方案已编译运行验证通过**（独立项目 19 个测试全过，演示可执行），
> 并已并入 a11cad 主代码（`crates/a11cad/src/entity/num.rs` + `shap.rs` + `angle.rs`）。
>
> **当前落地状态（2026-12-20）**：矩阵内核已作为几何表示加入，`Point` / `Line` /
> `Circle` / `Ellipse` / `BlockRef` 是 `Shap<...>` 的类型别名，`point` / `line` /
> `circle` / `block_ref` 是构造函数；`Entity` 枚举**保留**作为 serde / DXF 的 wire 格式，
> 通过 `shap_from_entity` / `entity_from_shap` 与矩阵互转。因此 JSON（`{"type":"Line",...}`）
> 和 DXF 读写不变、现有测试不受影响。把 `Entity` 枚举本身替换为矩阵、以及 §0 的命名重构
> 仍属待办。

### 为什么用矩阵

- 平面几何的平移、旋转、缩放、错切，统一用仿射变换表达；
- 多次变换可用结合律合并：`P*M1*M2*M3 = P*(M1*M2*M3)`，减少逐点计算；
- 因此各几何体类**不必各自实现 Move / Rotate / Scale**（这些方法本来也不属于
  "只有 new/del"的对象模型），只保留一种表示：变换矩阵。

### 矩阵约定（行向量，务必固定）

点用行向量 `P = [1, x, y]`，矩阵 `M` 为：

```
1    Dx   Dy
0    Xx   Xy
0    Yx   Yy
```

`P*M = (1, Dx + x*Xx + y*Yx, Dy + x*Xy + y*Yy)`。

六个参数槽位的固定含义（对外统一叫 `shape<X, Y, Xx, Xy, Yx, Yy>`）：

| 槽位 | 含义 | 矩阵位置 |
|---|---|---|
| `X` | `Dx`，x 平移 | 第 0 行第 1 列 |
| `Y` | `Dy`，y 平移 | 第 0 行第 2 列 |
| `Xx` | x 方向的 x 系数 | 第 1 行第 1 列 |
| `Xy` | x 方向的 y 系数 | 第 1 行第 2 列 |
| `Yx` | y 方向的 x 系数 | 第 2 行第 1 列 |
| `Yy` | y 方向的 y 系数 | 第 2 行第 2 列 |

> **方向由 `(Xx, Xy)` 决定**（不是列向量约定下的 `(Xx, Yx)`）。这一点曾按列向量
> 推导得出相反结论，已按本项目历史代码的行向量约定更正并验证。

### 泛型参数：`f64` 与 `Const<N>` 混用

- 坐标等运行时值用 `f64`；
- 已知的 `0 / 1 / -1` 用零大小类型 `Const<const N: i64>`（`Const<0>/Const<1>/Const<-1>`，
  即旧设计里的 `Zero/One/NegOne`），不占存储、避免无意义的乘加；
- 通过 `Num` trait 统一取值（`f64` 与 `Const<N>` 都实现），使二者可混用在六个槽位。

验证过的元素类型（括号内为六参数）：

| 元素 | 泛型类型是 | 六参数 | 说明 |
|---|---|---|---|
| point | `shape<f64,f64,Const<0>,Const<0>,Const<0>,Const<0>>` | `(x, y, 0, 0, 0, 0)` | 点 = 单位点 (0,0) 平移到 (x,y)；实测 16 字节 |
| line | `shape<f64,f64,f64,f64,Const<0>,Const<0>>` | `(x1, y1, dx, dy, 0, 0)` | 起点 (x1,y1)，方向 (dx,dy)=(Xx,Xy)；实测 32 字节 |
| circle | `shape<f64,f64,f64,Const<0>,Const<0>,f64>` | `(Ox, Oy, r, 0, 0, r)` | 单位圆 (cos,sin) 经 diag(r,r) 变换；实测 32 字节 |
| ellipse | `shape<f64,f64,f64,Const<0>,Const<0>,f64>` | `(Ox, Oy, Ra, 0, 0, Rb)` | 与圆同类型，靠 kind 区分语义 |
| block_ref | `shape<f64,f64,f64,f64,f64,f64>` | `(x, y, Sx·cos, Sy·sin, -Sx·sin, Sy·cos)` | 插入点 + 缩放 + 旋转，六参数全运行时 |

### 基础变换矩阵

| 变换 | 六参数 | 备注 |
|---|---|---|
| 单位 | `(0, 0, 1, 0, 0, 1)` | 全 `Const<N>`，零字节 |
| 平移 `(dx,dy)` | `(dx, dy, 1, 0, 0, 1)` | |
| 缩放 `(sx,sy)` | `(0, 0, sx, 0, 0, sy)` | |
| 旋转 `a` | `(0, 0, cos a, sin a, -sin a, cos a)` | 角度由 `Angle::unit_x/unit_y` 提供 |

### 组合与角度

- 组合 `compose(M1, M2)` 按行向量约定（先 M1 后 M2）：
  `P*M1*M2 = P*(M1*M2)`；结合律已测试通过。
- 旋转矩阵连乘等价于角度相加，故角度类定义 `Angle * Angle = 加`、`Angle / Angle = 减`；
  `Angle` 是运行时 `f64` 包装，**不能进 const 泛型**，所以旋转的四个线性槽位必须是 `f64`，
  只有 `0/1/-1` 能用 `Const<N>`。
- `Angle` 需提供 `degree()`（非 `get_degree`）、浮点近似比较、`normalize()` 到 `(-π, π]`。

### 一个矩阵不够时：加第二个

一个矩阵提供 6 个自由度，够用于 point / line / circle / ellipse / block_ref。
超出 6 个自由度的元素用"主矩阵 + 附加矩阵 + payload"：

- **arc**：椭圆主矩阵 5 个自由度 + 起止角 2 个 = 7，第二个矩阵用两列存
  `(cos start, cos end)` / `(sin start, sin end)`；
- **text / 多段线 / 标注**：位置旋转缩放进主矩阵，字符串 / 点列 / 样式引用进 `payload`，
  不能塞进矩阵。

`shape<kind> = { m1, m2, payload }`，`kind` 决定如何解释 m2 与 payload；
改任一部分都是 `del` + `new`（见 §0 核心语义）。

### 验证状态

- 独立项目 `E:\source\shape-matrix`：`cargo test` 19 passed，`cargo run` 通过；
- 已验证：Const 零大小、f64/Const 混用、点/线/圆/椭圆/图块六参数表示、
  行向量组合与结合律、角度重载与归一化；
- **未验证 / 待办**：arc 双矩阵、payload 元素、与本仓库 `Entity` 枚举的对接与重构。

---

## 1. 对象总览对照表

| # | AutoCAD VBA 对象（类名） | VBA 访问路径 | a11cad 新名 | 类别 | 实现状态 |
|---|---|---|---|---|---|
| 1 | Application (`AcadApplication`) | 根对象 | （无，去掉） | 根 | 不暴露 |
| 2 | Documents (`AcadDocuments`) | `Application.Documents` | `plans` | 集合 | ✅ 已实现（旧名 Documents） |
| 3 | Document (`AcadDocument`) | `Documents.Item` | `plan` | 对象 | ✅ 已实现（旧名 DocumentRef） |
| 4 | ModelSpace (`AcadModelSpace`) | `Document.ModelSpace` | `block` | 集合/块 | ✅ 已实现（旧名 ModelSpaceRef） |
| 5 | Block (`AcadBlock`) | `Blocks.Item` | `block` | 块 | ⚠️ 部分（仅等价于 ModelSpace） |
| 6 | Blocks (`AcadBlocks`) | `Document.Blocks` | `blocks`（待定） | 集合 | ❌ 未实现 |
| 7 | Entity (`AcadEntity`) | `ModelSpace.Item` | `element` | 基类 | ✅ 概念已实现（旧名 EntityRef） |
| 8 | Point (`AcadPoint`) | `ModelSpace.AddPoint` | `point` | 元素 | ✅ 已实现 |
| 9 | Line (`AcadLine`) | `ModelSpace.AddLine` | `line` | 元素 | ✅ 已实现 |
| 10 | Circle (`AcadCircle`) | `ModelSpace.AddCircle` | `circle` | 元素 | ✅ 已实现 |
| 11 | Arc (`AcadArc`) | `ModelSpace.AddArc` | `arc` | 元素 | ✅ 已实现 |
| 12 | LWPolyline (`AcadLWPolyline`) | `AddLightWeightPolyline` | `polyline` | 元素 | ❌ 未实现 |
| 13 | Polyline (`AcadPolyline`) | `AddPolyline` | `polyline` | 元素 | ❌ 未实现 |
| 14 | Ellipse (`AcadEllipse`) | `AddEllipse` | `ellipse` | 元素 | ❌ 未实现 |
| 15 | Spline (`AcadSpline`) | `AddSpline` | `spline` | 元素 | ❌ 未实现 |
| 16 | Text (`AcadText`) | `AddText` | `text` | 元素 | ❌ 未实现 |
| 17 | MText (`AcadMText`) | `AddMText` | `mtext` | 元素 | ❌ 未实现 |
| 18 | Hatch (`AcadHatch`) | `AddHatch` | `hatch` | 元素 | ❌ 未实现 |
| 19 | Dimension (`AcadDim*`) | `AddDim*` | `dimension` | 元素 | ❌ 未实现 |
| 20 | BlockReference (`AcadBlockReference`) | `InsertBlock` | `block_ref` | 元素 | ❌ 未实现 |
| 21 | Layers / Layer | `Document.Layers` | `layers` / `layer` | 表 | ❌ 未实现 |
| 22 | Linetypes / Linetype | `Document.Linetypes` | `linetypes` | 表 | ❌ 未实现 |
| 23 | TextStyles / TextStyle | `Document.TextStyles` | `text_styles` | 表 | ❌ 未实现 |
| 24 | DimStyles / DimStyle | `Document.DimStyles` | `dim_styles` | 表 | ❌ 未实现 |
| 25 | SelectionSets / SelectionSet | `Document.SelectionSets` | `selection_sets` | 集合 | ❌ 未实现 |
| 26 | Views / Viewports / Layouts | `Document.Views` 等 | `views` 等 | 集合 | ❌ 未实现 |
| 27 | Utility (`AcadUtility`) | `Document.Utility` | `utility` | 工具 | ❌ 未实现 |
| 28 | Database (`AcadDatabase`) | `Document.Database` | （内聚到 plan） | 数据 | ❌ 未实现 |

---

## 2. 逐对象清单

### 2.1 plans（顶层集合）
**VBA**：`Documents Collection`，类名 `AcadDocuments`
**VBA 访问**：`Application.Documents`
**a11cad 定义**：顶层集合，**其 id 即版本**；直接面向工具链，不经 Application。

**方法（主要）**

| VBA 方法 | 含义 | a11cad 现状 |
|---|---|---|
| `Add` | 新建图纸 | ✅ `new_document()` |
| `Open(path)` | 打开 DXF | ✅ `open_document()` |
| `Item(index/id)` | 取某张图纸 | ✅ `item(id)` |
| `GetExtensionDictionary` | 扩展字典 | ❌ |
| `GetXdata` / `SetXdata` | 扩展数据读写 | ❌ |

**属性（主要）**

| VBA 属性 | 含义 | a11cad 现状 |
|---|---|---|
| `Count` | 图纸数量 | ✅ `count()` |
| `Application` | 所属应用 | ⛔ 去掉（无 Application） |
| `Name` / `VBE` | 集合名 / VBA 环境 | ❌ 不适用 |
| `id`（a11cad 自定义） | **版本标识** | ⚠️ 待落地（见 §0、§6） |

---

### 2.2 plan（单个图纸 / 方案）
**VBA**：`Document Object`，类名 `AcadDocument`
**VBA 访问**：`Documents.Item` / `Application.ActiveDocument`（VBA 中 `ThisDrawing`）
**a11cad 定义**：一个 plan = 一张图纸；携带 id（版本）、路径、脏标记、块集合。

**方法（主要）**

| VBA 方法 | 含义 | a11cad 现状 |
|---|---|---|
| `Save` | 保存到已有路径 | ✅ `save()` |
| `SaveAs(path)` | 另存为 | ✅ `save_as()` |
| `Close` | 关闭 | ✅ `close()` |
| `Activate` | 设为活动 | ✅ `activate()` |
| `New` | 新建 | ✅（由 plans.Add 承担） |
| `Open` | 打开 | ✅（由 plans.Open 承担） |
| `Regen` | 重生成 | ❌ |
| `CopyObjects` | 复制对象到另一文档 | ❌ |
| `Export` / `Import` / `WBlock` | 导入导出 / 写块 | ❌ |
| `SendCommand` | 执行命令 | ✅ `POST /api/command`（功能等价） |
| `GetVariable` / `SetVariable` | 系统变量 | ❌ |
| `Undo`（a11cad 自定义，plan 级） | 撤销最近一次 del+new，取回老版本 | ⚠️ 待落地 |
| `Redo`（a11cad 自定义，plan 级） | 重做，重新放回被撤销的版本 | ⚠️ 待落地 |
| `StartUndoMark` / `EndUndoMark` | Undo 标记 | ❌（a11cad 用 plan 级队列替代） |
| `PurgeAll` | 清理未用对象 | ❌ |
| `AuditInfo` | 审计 | ❌ |
| `HandleToObject` / `ObjectIDToObject` | 句柄/ID 转对象 | ❌ |
| `PostCommand` / `LoadShapeFile` | 后续命令 / 形文件 | ❌ |

**属性（主要）**

| VBA 属性 | 含义 | a11cad 现状 |
|---|---|---|
| `Name` | 图纸名 | ✅ `info().name` |
| `Path` / `FullName` | 路径 | ✅ `info().path` |
| `Saved` | 是否已保存（未修改） | ✅ `info().dirty` 取反 |
| `Active` | 是否活动 | ✅（管理器 active） |
| `ReadOnly` | 只读 | ❌ |
| `ModelSpace` | 模型空间 | ✅ → `block()` |
| `PaperSpace` | 图纸空间 | ❌（2D 暂不需要） |
| `Blocks` | 块集合 | ❌ |
| `Layers` / `Linetypes` / `TextStyles` / `DimStyles` | 各类表 | ❌ |
| `SelectionSets` | 选择集 | ❌ |
| `Views` / `Viewports` / `Layouts` | 视图/视口/布局 | ❌ |
| `Utility` | 工具对象 | ❌ |
| `Database` | 数据库对象 | ⛔ 内聚到 plan，不单独暴露 |
| `ActiveLayer` / `ActiveLinetype` / `ActiveSpace` 等 | 活动对象 | ❌ |
| `Width` / `Height` / `Limits` | 图纸尺寸 | ❌ |
| `WindowState` / `WindowTitle` / `HWND` | 窗口状态 | ❌ |
| `id`（a11cad 自定义） | 版本/id | ✅ `Id`（kind=Drawing） |

---

### 2.3 block（块；原 ModelSpace / Block）
**VBA**：`ModelSpace Collection`（`AcadModelSpace`，继承 `AcadBlock`）；`Block Object`（`AcadBlock`）
**VBA 访问**：`Document.ModelSpace` / `Blocks.Item`
**a11cad 定义**：2D 图元容器。AutoCAD 中 `ModelSpace` 实质是名为 `*MODEL_SPACE` 的块，
故 a11cad 统一按块建模；`Block` 的 `Bind / Detach / Reload / Unload` 等 XRef 操作 2D 阶段不需要。

**方法（主要）**

| VBA 方法 | 含义 | a11cad 现状 |
|---|---|---|
| `AddPoint` | 加点 | ✅ `add_point()` |
| `AddLine` | 加线 | ✅ `add_line()` |
| `AddCircle` | 加圆 | ✅ `add_circle()` |
| `AddArc` | 加圆弧 | ✅ `add_arc()` |
| `AddEllipse` | 加椭圆 | ❌ |
| `AddPolyline` / `AddLightWeightPolyline` | 加多段线 | ❌ |
| `AddSpline` | 加样条 | ❌ |
| `AddText` / `AddMText` | 加文字 | ❌ |
| `AddHatch` | 加填充 | ❌ |
| `AddSolid` / `Add3DFace` / `AddTrace` / `AddRegion` | 加面域/实体 | ❌ |
| `AddDim*` | 加各类标注 | ❌ |
| `AddLeader` / `AddTolerance` / `AddTable` | 引线/公差/表格 | ❌ |
| `InsertBlock` / `AddMInsertBlock` | 插入块 | ❌ |
| `AttachExternalReference` | 附着外部参照 | ❌ |
| `AddAttribute` / `AddCustomObject` | 属性/自定义对象 | ❌ |
| `Item(index)` | 取某元素 | ✅ `item(index)` |
| `GetExtensionDictionary` / `GetXdata` / `SetXdata` | 字典/扩展数据 | ❌ |
| `Bind` / `Detach` / `Reload` / `Unload` | 块/XRef 操作 | ❌（2D 不适用） |

**属性（主要）**

| VBA 属性 | 含义 | a11cad 现状 |
|---|---|---|
| `Count` | 元素数量 | ✅ `count()` |
| `Name` / `Comments` | 块名/注释 | ❌ |
| `Origin` | 原点 | ❌ |
| `Units` / `Layout` | 单位/布局 | ❌ |
| `BlockScaling` / `Explodable` / `IsDynamicBlock` / `IsLayout` / `IsXRef` | 块行为标志 | ❌ |
| `Application` / `Document` / `Handle` / `ObjectID` / `OwnerID` | 引用/标识 | ⛔/❌ |
| `Modified` | 修改标记 | ✅（由 plan.dirty 承担） |

---

### 2.4 element（元素；原 Entity 及子类）

#### 2.4.1 element 基类（VBA `AcadEntity`）
所有元素共有的方法与属性。

**通用方法（VBA）**：`Delete`、`Move`、`Copy`、`Rotate`、`Rotate3D`、`Mirror`、`Mirror3D`、`Offset`、`ScaleEntity`、`TransformBy`、`ArrayPolar`、`ArrayRectangular`、`Update`、`Highlight`、`IntersectWith`、`GetBoundingBox`、`GetExtensionDictionary`、`GetXdata`、`SetXdata`

**通用属性（VBA）**：`Layer`、`Linetype`、`LinetypeScale`、`Lineweight`、`Color`、`TrueColor`、`EntityTransparency`、`Visible`、`Normal`、`Thickness`、`Hyperlinks`、`Handle`、`ObjectID`、`ObjectName`、`OwnerID`、`PlotStyleName`、`Material`、`HasExtensionDictionary`、`Application`、`Document`、`Modified`

**a11cad 现状**：变更方法只有 `new` / `del`——`del` ✅（`EntityRef.delete()`）、
`new` ✅（`add_*` 系列）；`get` ✅（读取）。上述 VBA 通用方法（`Move`/`Copy`/`Rotate`/
`Update` 等）**不单独实现**，统一表达为 `del` 老版本 + `new` 新版本（见 §0 核心语义）。
> 当前代码有 `EntityRef.modify()` / `replace_entity()` 属原地替换，与 core 语义冲突，待改造。

#### 2.4.2 point（点）
- **VBA**：`Point Object`，`AcadPoint`；创建 `ModelSpace.AddPoint`
- **数据字段**：`Coordinates`（VBA 为 3 元组）→ a11cad `{x, y}`（2D）
- **通用**：继承 element 全部方法/属性
- **a11cad**：✅ 已实现（`Entity::Point { x, y }`）

#### 2.4.3 line（线）
- **VBA**：`Line Object`，`AcadLine`；创建 `ModelSpace.AddLine`
- **数据字段**：`StartPoint`、`EndPoint`、`Angle`、`Length`、`Delta`
- **通用**：继承 element 全部方法/属性
- **a11cad**：✅ 已实现（`Entity::Line { x1, y1, x2, y2 }`）

#### 2.4.4 circle（圆）
- **VBA**：`Circle Object`，`AcadCircle`；创建 `ModelSpace.AddCircle`
- **数据字段**：`Center`、`Radius`、`Area`、`Circumference`、`Normal`、`Thickness`
- **通用**：继承 element 全部方法/属性
- **a11cad**：✅ 已实现（`Entity::Circle { cx, cy, r }`）

#### 2.4.5 arc（圆弧）
- **VBA**：`Arc Object`，`AcadArc`；创建 `ModelSpace.AddArc(Center, Radius, StartAngle, EndAngle)`
- **数据字段**：`Center`、`Radius`、`StartAngle`、`EndAngle`、`StartPoint`、`EndPoint`、`ArcLength`、`Area`、`TotalAngle`
- **通用**：继承 element 全部方法/属性
- **a11cad**：✅ 已实现（`Entity::Arc { cx, cy, r, start, end }`）
- **注意**：VBA ActiveX 角度单位为**弧度**，a11cad 直接存 **DXF 度数**（组码 50/51），不做转换。

#### 2.4.6 其他元素（均未实现）
| VBA 对象（类名） | 关键数据字段 / 方法 |
|---|---|
| LWPolyline (`AcadLWPolyline`) | `Coordinates`、`Closed`、`Area`、`Elevation`、`ConstantWidth`；`AddLightWeightPolyline` |
| Polyline (`AcadPolyline`) | `Coordinates`、`Closed`、`Area`；`AddPolyline` |
| Ellipse (`AcadEllipse`) | `Center`、`MajorAxis`、`AxisRatio`、`StartAngle`、`EndAngle`；`AddEllipse` |
| Spline (`AcadSpline`) | `ControlPoints`、`FitPoints`、`Degree`、`Closed`；`AddSpline` |
| Text (`AcadText`) | `InsertionPoint`、`TextString`、`Height`、`Rotation`、`StyleName`、`Alignment`；`AddText` |
| MText (`AcadMText`) | `InsertionPoint`、`TextString`、`Height`、`Width`、`Columns`、`StyleName`；`AddMText` |
| Hatch (`AcadHatch`) | `PatternName`、`PatternType`、`PatternScale`、`PatternAngle`；`AddHatch` |
| Dimension (`AcadDimAligned`/`AcadDimRotated`/…) | `Measurement`、`TextOverride`、`DefPoint*`；`AddDim*` |
| BlockReference (`AcadBlockReference`) | `Name`、`InsertionPoint`、`Rotation`、`XScaleFactor`…；`InsertBlock` |
| Solid / 3DFace / Trace / Region / Leader / Tolerance / Table / XLine / Ray | 各自几何字段；对应 `Add*` |

---

### 2.5 其他表与集合（plan 下属；均未实现）

| VBA 对象（类名） | 主要方法 | 主要属性 |
|---|---|---|
| Layers / Layer (`AcadLayers`/`AcadLayer`) | `Add`、`Item`、`Delete`、`Count` | `Name`、`Color`、`Linetype`、`LayerOn`、`Frozen`、`Locked`、`Plottable` |
| Linetypes / Linetype | `Add`、`Item`、`Load`、`Count` | `Name`、`Description` |
| TextStyles / TextStyle | `Add`、`Item`、`Count` | `Name`、`FontFile`、`Height`、`WidthFactor` |
| DimStyles / DimStyle | `Add`、`Item`、`Count` | `Name` |
| SelectionSets / SelectionSet | `Add`、`AddItem`、`Delete`、`Item`、`Select`、`SelectAll`、`SelectOnScreen`、`RemoveItems`、`Highlight`、`Count` | `Name` |
| Views / Viewport / Layouts | `Add`、`Item`、`Delete`、`Count` | `Name`、`Center`、`Height`、`Width` |
| Utility (`AcadUtility`) | `GetPoint`、`GetAngle`、`GetDistance`、`GetString`、`GetInteger`、`GetReal`、`GetEntity`、`GetKeyword`、`PolarPoint`、`AngleFromXAxis`、`Distance` | `Application`、`Document` |
| Database (`AcadDatabase`) | 各表访问 | 图层/线型/样式等表集合 |

---

## 3. 与旧结构的差异说明

| 维度 | AutoCAD VBA / 旧 a11cad | a11cad 新定义 |
|---|---|---|
| 顶层 | `Application` → `Documents` | 直接 `plans`（去掉 Application） |
| 集合命名 | `Documents` | `plans` |
| 单文档 | `Document` | `plan` |
| 图元容器 | `ModelSpace`（+ 独立 `Blocks`） | 统一 `block`（2D 按块处理） |
| 图元 | `Entity` | `element` |
| id 语义 | 句柄 / ObjectID | **版本标识**（a11-id，含时间位） |
| 变更方法 | `Modify` + 大量 `Move/Copy/Rotate/…` | **只有 `new` / `del`**；修改 = `del` 进 undo 队 + `new` 进文档 |
| 历史 | 无（原地覆盖） | undo 队列保留老版本，形成版本链 |

> a11cad 保留对象**功能分层**（集合 → 文档 → 容器 → 元素）与命名，
> 因为这是功能性事实；但去掉 Application、合并 ModelSpace 与 Block、
> 引入版本 id、把一切变更收敛为 `new`/`del`，均是 a11cad 自己的结构设计。

---

## 4. 实现状态矩阵

> 按核心语义，所有对象的变更只有 `new` / `del` 两列；"改"一律是
> `del`（进 undo 队）+ `new`（进文档）的组合，不设原地 `modify`。
> 下表的 `new` 列即对象的 `new` 方法，`del` 列即对象的 `del` 方法。

| 对象 | 结构体（旧名） | 读(get) | new | del | HTTP | GUI | CLI/shell |
|---|---|---|---|---|---|---|---|
| plans | `Documents` | ✅ | ✅(Add/Open) | ✅(close) | ✅ | ✅ | ✅ |
| plan | `DocumentRef` | ✅ | ✅(新建/打开) | ✅(close) | ✅ | ✅ | ✅ |
| block | `ModelSpaceRef` | ✅ | ✅(Add*) | ⚠️ 待补 | ✅ | 部分 | ✅ |
| element（基类） | `EntityRef` | ✅ | ✅(add_*) | ✅(delete) | ✅ | ❌ | 部分 |
| point | `Entity::Point` | ✅ | ✅ | ✅ | ✅ | ❌ | ✅ |
| line | `Entity::Line` | ✅ | ✅ | ✅ | ✅ | ❌ | ✅ |
| circle | `Entity::Circle` | ✅ | ✅ | ✅ | ✅ | ❌ | ✅ |
| arc | `Entity::Arc` | ✅ | ✅ | ✅ | ✅ | ❌ | ✅ |
| 其他元素 / 表 / 集合 | — | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

---

## 5. 命名与单位注意点

1. **角度**：VBA ActiveX 用弧度，DXF / a11cad 用度。清单中 arc 的 `start`/`end` 为度。
2. **`block` 与 `blocks`**：a11cad 当前把 `ModelSpace` 直接叫 `block`；若将来支持命名块集合，
   建议 `blocks`（集合）与 `block`（单个块定义）分层，避免与"模型空间块"混淆。
3. **version id**：每个对象的 `Id` 带时间戳即版本号；`new` 分配新版本 id，
   `del` 把老版本移入 undo 队列。kind 分配见 §0「kind 分配」；文档 id 已切到
   `IdKind::Plan`（`0x1001`）。当前 `DocumentManager` 仍无 undo 队列，版本链机制需重构落地。
4. **`del` 不等于销毁**：`del` 是"从文档移出并保留到 undo 队列"，对象实体不销毁，
   故 id 仍可追溯；这与 VBA `Delete`（真删除）语义不同。
5. **undo / redo 只在 plan 级**：每个 plan 有自己的 undo 队列与 redo 队列；
   `block` 与 `element` 不带队列，它们的变更由所属 plan 统一记录与撤销/重做。
6. **VBA 专有对象不引入**：`Application`、`Database`、`Utility`、`VBE`、窗口/打印相关对象
   与 2D 核心无关，按 Clean Room 原则只借鉴层次，不照搬对象数量。

---

## 6. 待确认项

1. ~~undo / redo 队列的归属与是否需要 redo~~ **已确认**：队列是 **plan（文档）级别**，
   每个 plan 持有自己的 undo 队列与 redo 队列，`block` 及以下不含队列；需要 redo。
   仍待定：队列是否需要容量上限（超出丢弃最老版本），以及容量取多少。
2. **版本链的粒度**：`del` + `new` 产生的版本链，是同一"逻辑对象"（如同一条线）的多个版本，
   还是每次 `new` 都是全新独立对象？即是否需要一个稳定的"逻辑 id"把各版本串起来
   （当前 `Id` 含时间戳，可直接当版本号，但同链版本间的关系未建模）。
   kind 已分配完成（§0），但 id 内没有"逻辑 id"字段，若需要串链须另设字段或约定。
3. **是否立即改名 + 语义重构**：本次只产出清单，代码仍是旧命名（Application/Documents/…）
   且 `modify`/`replace_entity` 是原地替换。若确认，下一步按本清单：
   ① 把 `objects` 模块改名为 `plans/plan/block/element`；
   ② 移除 `modify`/`replace_entity`，统一为 `new`/`del`；
   ③ 在每个 plan 上落地 undo / redo 队列与版本链；
   ④ 同步 CLI / HTTP / GUI / shell / 文档。
4. **block 是否再拆**：`block`（模型空间）与将来的 `blocks`（命名块集合）是否分两层。
5. ~~元素的几何表示方案~~ **已验证可行**：采用六参数行向量矩阵 `shape<X,Y,Xx,Xy,Yx,Yy>`，
   `f64` 与 `Const<N>`（零大小常量）混用，详见 §0.5。独立项目 `E:\source\shape-matrix`
   已编译运行、19 个测试通过。仍待定：是否把 a11cad 主代码从 `Entity` 枚举字段
   重构为 §0.5 的矩阵表示（与命名重构一并做），以及 arc/text 等超出 6 自由度元素的
   第二矩阵与 payload 的具体格式。
