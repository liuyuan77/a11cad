# a11cad

> 通过黑盒观察独立实现的 Rust 2D CAD 可执行程序，兼容 AutoCAD / LibreCAD 的 DXF 工作流，属于 A11 工具链。

## 项目状态

已实现文档闭环（新建 / 打开 / 保存 / 全部保存）、Tauri GUI 骨架与 HTTP 接口，均已通过 MSVC 工具链编译验证。画布绘制与更多图元仍在规划中。

## 实现路线：黑盒独立实现（Clean Room）

a11cad **不基于、不翻译、不复制** LibreCAD 或 AutoCAD 的源代码。实现路径是：

1. 运行 AutoCAD / LibreCAD，观察其公开行为：命令、交互方式、界面功能，以及 DXF / DWG 文件的读写结果；
2. 以公开文件格式规范（DXF / DWG 规范、公开文档）和黑盒观察结果为规格；
3. 独立设计架构、独立编写代码，从零实现相同功能与数据兼容性。

版权法的基本原则：**版权保护表达，不保护思想、功能、算法和文件格式**。实现相同功能、读写相同格式、提供相近的操作方式，本身不构成复制。

### 合规前提

这条路线成立依赖以下前提，实现者必须遵守：

1. 不访问、不阅读、不复制 LibreCAD / AutoCAD 的源代码；
2. 不照搬可识别的表达：变量名、注释、错误提示文案、菜单与帮助文本、图标、UI 布局细节。窗口内图标一律自行绘制为 SVG（见"GUI 约定"）；
3. 规格只来自公开规范与黑盒观察，不来自源码；
4. 保留独立开发的过程记录（规格文档、设计决策、提交历史），以备证明独立创作。

> "观察运行程序的行为"与"阅读源码"是两回事：前者是合法的实现参考，后者会使独立实现的主张失效。

### 参考资料（黑盒规格来源）

**首选：Autodesk 官方在线帮助（网页版，简体中文 / 英文，按主题查阅）**

- 中文：https://help.autodesk.com/view/ACD/2026/CHS/
- 英文：https://help.autodesk.com/view/ACD/2026/ENU/
- 换版本号可看其他年份（如 `2018`、`2025`）：`https://help.autodesk.com/view/ACD/<年份>/CHS/`
- 静态条目页（`https://help.autodesk.com/cloudhelp/2026/CHS/AutoCAD-Core/files/*.htm`）正文可被程序直接读取，适合按主题（命令、快捷键、系统变量、用户手册章节）精确查阅。

**离线备份**

- `docs/AutoCAD_Users_Guide_EN.pdf` —— Autodesk 官方《AutoCAD User's Guide》英文版，来自 Autodesk 官网（`images.autodesk.com`）。Autodesk 中文版没有独立 PDF（只有需安装的离线帮助程序），故存英文版备查。

**待补**

- DXF / DWG 公开格式规范（后续补充链接）。

> 这些资料仅用于了解**公开行为与功能**，不得从中提取任何受版权保护的表达（界面文案、图标、帮助文本原文）照搬进本项目。

## 架构：workspace + 核心库 + 三个入口

a11cad 采用与 A11 项目一致的 Cargo workspace 结构（参照 A11 的 `infodev` crate）：**一个核心库 + 三个可执行入口，四者共用同一套 lib 代码**。

```text
[workspace]  a11cad
└── crates/a11cad/             # 一个 crate，四个目标
    ├── [lib] a11cad           # 核心库：实体、文档、DXF、导出、HTTP 路由
    ├── [[bin]] a11cad         # CLI 入口
    ├── [[bin]] a11cad-gui     # GUI 入口（Tauri 2 + HTML 前端）
    └── [[bin]] a11cad-http    # HTTP 服务入口（axum）
```

- **核心库**（`src/lib.rs`）：实体模型、文档管理、DXF 读写、导出、HTTP 路由与版本文本，所有入口都从这里取逻辑，避免重复；
- **CLI**（`a11cad`）：命令行入口，支持单条命令、交互式 `shell` 与 `.scr` 脚本（见下方"统一命令层"）；
- **GUI**（`a11cad-gui`）：**Tauri 2** 桌面窗口，方案与 A11 的 `nvwa` 一致（`tauri.conf.json` + `dist/index.html`）。前端通过 `invoke` 调用 Rust 命令，命令体只做薄封装、逻辑转发给 lib；
- **HTTP 服务**（`a11cad-http`）：把核心库能力以 REST 端点暴露给外部程序（见下方"HTTP 接口"）。

三个入口都只做壳层封装，业务逻辑在 lib 中，因此 CLI / GUI / HTTP 始终共用同一套实现。

## 对象模型是唯一真源：命令 / HTTP / GUI 都是对象方法

设计核心：**以公开的 VB / ActiveX 对象模型为基础定义对象（结构体），对象的增删改查就是它自己的方法；命令、HTTP、GUI 都只是"在某个对象上调用某个方法"的不同编码。** 对象才是唯一真源，不重复实现业务语义。

> **对象清单与目标命名**：AutoCAD VBA/ActiveX 每个对象的名称、方法、属性全集，以及 a11cad 的目标结构映射（去掉 `Application` 顶层 → `plans`（id 即版本）→ `plan` → `block`（原 ModelSpace，2D 按块处理）→ `element`（点/线/圆/圆弧等）），见 [docs/OBJECT_MODEL.md](docs/OBJECT_MODEL.md)。该文档只确定目标命名与层次，**当前代码仍使用旧命名**（`Application`/`Documents`/`DocumentRef`/`ModelSpaceRef`/`EntityRef`），改名重构待确认。
>
> **核心语义**：对象不可变，只有 `new` / `del` 两个方法；"修改" = `del` 老版本（进 undo 队列，保留历史）+ `new` 新版本（进对应文档）。`Id` 带时间戳即版本号，多次修改形成版本链。VBA 的 `Modify`/`Move`/`Rotate` 等不作为对象方法实现，统一表达为 `del` + `new`。当前代码的 `modify`/`replace_entity` 属原地替换，与核心语义冲突，待改造。
>
> **undo / redo 是 plan（文档）级别**：每个 plan 持有自己的 undo 队列与 redo 队列，`block` 及 `element` 不含队列；undo 取回老版本、当前版本进 redo 队，redo 反向。队列容量上限待定。
>
> **元素的几何表示（已并入主代码）**：统一用六参数行向量矩阵 `shape<X,Y,Xx,Xy,Yx,Yy>`，运行时值用 `f64`、已知的 `0/1/-1` 用零大小类型 `Const<N>`；点/线/圆/椭圆/图块各有对应六参数，多次变换用结合律合并。矩阵内核在 `entity/num.rs` + `entity/shap.rs`，`Point`/`Line`/`Circle`/`Ellipse`/`BlockRef` 是类型别名；`Entity` 枚举保留为 serde/DXF 的 wire 格式，与矩阵互转。完整约定见 [docs/OBJECT_MODEL.md](docs/OBJECT_MODEL.md) §0.5。

### 对象层次与方法

`src/objects/mod.rs` 定义句柄类型（`Application` / `Documents` / `DocumentRef` / `ModelSpaceRef` / `EntityRef`），方法挂在对应对象上：

| 对象 | 方法 |
|---|---|
| `Application` | `documents()` · `active_document()` · `active_info()` |
| `Documents` | `add()` · `open(path)` · `item(id)` · `count()` · `infos()` · `save_all()` |
| `Document` | `save()` · `save_as(path)` · `close()` · `activate()` · `modelspace()` · `info()` |
| `ModelSpace` | `add_point()` · `add_line()` · `add_circle()` · `add_arc()` · `add_entity()` · `item(index)` · `entities()` · `count()` |
| `Entity` | `get()` · `modify(entity)` · `delete()` |

**句柄链式调用**：VB 是 COM 引用模型，Rust 里对象存在 `DocumentManager` 的 `Vec` 中。这里用持有 `&mut DocumentManager` 的句柄解决——导航方法消费 self 把借用传给子对象，动作方法取 `&mut self`：

```rust
Application::new(&mut mgr)
    .documents().add()          // Documents.Add → Document
    .modelspace()               // Document.ModelSpace
    .add_line(0.0, 0.0, 10.0, 10.0)?; // ModelSpace.AddLine
```

### 各入口都是对象方法的编码

| 入口 | 编码形式 | 最终调用 |
|---|---|---|
| CLI `a11cad <命令>` | 文本命令 | `parse_text` → `Command` → `execute` → 对象方法 |
| CLI `a11cad shell` | 逐行交互 + 逐点提示 | 状态机 → `Command` → `execute` → 对象方法 |
| CLI `a11cad script <文件>` | `.scr` 脚本每行 | `parse_text` → `execute` → 对象方法 |
| HTTP `POST /api/command` | JSON 命令或文本 | `Command`/`parse_text` → `execute` → 对象方法 |
| HTTP 资源端点 | REST URL + JSON | 查询走对象句柄；增删改走 `Command` → 对象方法 |
| GUI Tauri 命令 | 前端调用 | 构造 `Command` → `execute` → 对象方法（含命令面板 `exec_text`） |

`src/command/mod.rs` 现在是**薄编码层**：`Command` 枚举按对象分组（Documents / Document / ModelSpace / Entity / Application），`execute` 只做"定位对象 → 调对象方法 → 包装回显"，不再直接实现业务语义。`parse_text` / `resolve_alias` 提供文本解析与别名表（`L`→LINE、`C`/`CI`→CIRCLE、`A`→ARC 等）；`src/shell/mod.rs` 只做输入采集。

> 例如 `L 0 0 10 10`、`{"command":{"cmd":"Line",...}}`、`POST /api/documents/{id}/modelspace`、GUI 的"直线"按钮——四者最终都是 `ModelSpace.add_line(...)`。

对象/命令名是功能性事实，不受版权保护；只借鉴对象层次与命令词汇，结构体、方法签名与实现全部自行设计，符合 Clean Room / MIT 路线。

**CLI 用法示例**：

```bash
a11cad version                       # 版本
a11cad NEW                           # 新建图纸
a11cad L 0 0 10 10                   # 画线（别名 L）
a11cad shell                         # 交互式：输入 LINE → 逐点提示 → 输入坐标
a11cad script draw.scr               # 执行脚本
```

`.scr` 脚本每行一条命令（`;` 开头为注释），例如：

```text
; 画一张简单图纸
NEW
L 0 0 10 10
C 5 5 2
SAVEAS C:/temp/demo.dxf
```

文档 id 使用独立 MIT crate `a11-id`（位于 `E:\source\a11-id`）的 `Id` 类型（kind = `Plan`，`0x1001`），其 wire 格式与 A11 的 `Id` 同构，便于日后对接；**A11 仓库未做任何改动**，a11cad 也不依赖 `a11-core`，避免引入 `rusqlite` 等重依赖。

许可意义：由于 a11cad 是独立实现且采用 MIT 许可，核心库被链接、各入口共用 lib，都不会引入 GPL 义务。A11 可直接调用 CLI / HTTP，也可链接核心库（MIT 不传染）。

## GUI 约定：窗口内图标全部使用 SVG

Tauri 窗口内的所有图标（工具栏、菜单项、面板按钮、状态提示等）**一律使用 SVG 格式**，不引入 PNG / ICO / BMP 等位图图标。

- 图标以 `<svg>` 内联或 `dist/icons/*.svg` 文件形式引入前端，由 HTML/CSS 统一控制尺寸与配色；
- SVG 图标必须是本项目**自行绘制**的简洁几何图形，不复制 AutoCAD / LibreCAD 或其他项目的图标资源（无论位图还是矢量）；
- 该约定同时服务于两个目标：界面在高分屏下保持清晰、以及维持"黑盒独立实现"的合规边界（图标属于可识别的表达，不能照搬）；
- 唯一的例外是 Windows 应用图标 `icons/icon.ico`——它属于操作系统层面的程序图标，不在"窗口内"范围，用于生成可执行文件资源。

## 为什么做这个项目

- 用 Rust 实现一套独立、轻量的 2D CAD 引擎；
- 兼容 AutoCAD / LibreCAD 使用的 DXF 工作流；
- 作为独立可执行程序接入 A11 工具链，与现有 Rust 项目保持技术栈一致；
- 代码以 MIT 许可释放，不附带 GPL 的传染义务。

## 目标特性（规划）

- [x] 2D 几何实体（最小集）：点、线、圆、圆弧（更多图元待补）
- [x] DXF R12 最小读写：LINE / CIRCLE / ARC / POINT，可往返保存与打开
- [ ] 图层、块、标注等图纸语义
- [ ] 文件转换：`dxf2pdf`、`dxf2svg`
- [x] 文档管理：新建 / 打开 / 保存 / 全部保存（多文档标签 + 脏标记）
- [ ] 以独立可执行程序形式提供，通过命令行参数与文件交换，与 A11 其他工具协作
- [x] GUI 骨架：Tauri 窗口 + "开始"选项卡（新按钮 / 磁贴入口 / 最近文档区）
- [ ] 图形界面其余功能（后期）

> 除勾选项外，其余均为规划，不代表已实现。

### 文件操作（已实现）

GUI 工具栏与快捷键完成 CAD 第一步的文档闭环：

| 操作 | 按钮 | 快捷键 | 行为 |
|---|---|---|---|
| 新建 | 新建 | `Ctrl+N` | 创建空图纸（未命名-N）并设为活动 |
| 打开 | 打开 | `Ctrl+O` | 文件对话框选 DXF → 解析图元加载到新标签；取消不改动 |
| 保存 | 保存 | `Ctrl+S` | 有路径直接写回；首次保存弹「另存为」 |
| 全部保存 | 全部保存 | `Ctrl+Shift+S` | 保存所有脏图纸；未保存过的新图纸逐个弹「另存为」 |

- 逻辑在核心库 `document` 模块（`DocumentManager` / `Document`），CLI 与 GUI 共用；
- GUI 层只做 Tauri command 薄封装 + `rfd` 文件对话框（与 A11 的 `nvwa` 同款）；
- 图纸标签栏显示文件名、脏标记（圆点）与关闭按钮，可点击切换活动图纸；
- 保存格式为最小 DXF R12（AC1009），仅含 ENTITIES 段四类图元，可被其他 CAD 打开。

### 开始选项卡（已实现骨架）

GUI 启动后默认显示"开始"选项卡，布局参照 AutoCAD / Windows 开始菜单的公开交互：

- 标题栏左侧的四格"开始"按钮：点击展开/收起开始面板；`Esc` 收起；
- 顶部"开始 / 绘图"选项卡：在开始面板与绘图画布之间切换；
- 开始面板：搜索框、磁贴区（新建 / 打开 / 最近使用的文档 / 样板 / 样例文件）、最近文档列表、侧边栏（文档管理 / 设置 / 帮助）；
- 窗口内**所有图标均为本项目自行绘制的内联 SVG**（见"GUI 约定"），无位图、无第三方图标资源；
- 开始面板磁贴中的"新建 / 打开 / 保存 / 全部保存"已接入真实命令；"样板 / 样例文件"及侧边按钮仍为占位（点击提示"功能待实现"）。

## HTTP 接口

`a11cad-http` 以 REST 端点暴露核心库能力，供 A11 工具链、脚本或其他服务通过 HTTP 调用。默认只监听本地回环 `127.0.0.1:3030`，不对外网卡开放。

> 字段级详细说明、与 AutoCAD VBA/ActiveX 对象模型的逐项映射、curl / PowerShell / VBA 调用示例及限制清单见 [docs/HTTP_API.md](docs/HTTP_API.md)。
>
> 文档 `id` 为稳定 id（a11-id 的 base64 字符串），关闭文档不会引起其他 id 变化；图元 `index` 仍为数组下标，删除后会前移。

### 对象模型映射

端点的组织层次**参考公开的 AutoCAD ActiveX/VBA 对象模型**（`Application → Documents → Document → ModelSpace → Entity`），只借鉴这种"功能分层思想"——功能与接口组织方式不受版权保护。路径命名、JSON 结构与实现均为本项目自行设计，不复制任何专有表达。

| 对象模型概念 | HTTP 端点 |
|---|---|
| `Application` 版本 / 状态 | `GET /api/version`、`GET /api/application` |
| `Documents` 集合 | `GET /api/documents`（列表）、`POST /api/documents`（新建）、`POST /api/documents/open` |
| `Document.Activate` / `Save` / `SaveAs` / `Close` | `POST /api/documents/{id}/activate`、`/save`、`/saveas`、`DELETE /api/documents/{id}` |
| 全部文档保存 | `POST /api/documents/saveall` |
| `ModelSpace` 集合 | `GET /api/documents/{id}/modelspace`、`POST /api/documents/{id}/modelspace` |
| `ModelSpace.Item` / `Entity.Delete` | `GET`、`DELETE /api/documents/{id}/modelspace/{index}` |

### 端点清单

| 方法 | 路径 | 请求体 | 说明 |
|---|---|---|---|
| GET | `/api/version` | — | 返回产品名与版本 |
| GET | `/api/application` | — | 应用状态与活动文档摘要 |
| GET | `/api/documents` | — | 所有文档摘要（id / 名称 / 路径 / 脏标记 / 图元数） |
| POST | `/api/documents` | — | 新建空图纸，返回摘要 |
| POST | `/api/documents/open` | `{"path":"..."}` | 打开 DXF，返回摘要 |
| POST | `/api/documents/saveall` | — | 保存所有脏图纸，返回已保存名称列表 |
| GET | `/api/documents/{id}` | — | 单张图纸摘要 |
| DELETE | `/api/documents/{id}` | — | 关闭图纸（204） |
| POST | `/api/documents/{id}/activate` | — | 设为活动图纸 |
| POST | `/api/documents/{id}/save` | — | 保存到已有路径 |
| POST | `/api/documents/{id}/saveas` | `{"path":"..."}` | 另存为 |
| GET | `/api/documents/{id}/modelspace` | — | 图元列表 |
| POST | `/api/documents/{id}/modelspace` | 图元 JSON | 添加图元，返回图纸摘要 |
| GET | `/api/documents/{id}/modelspace/{index}` | — | 取单个图元 |
| DELETE | `/api/documents/{id}/modelspace/{index}` | — | 删除图元，返回图纸摘要 |

图元 JSON 使用内部标记 `type`，例如：

```json
{"type":"Line","x1":0.0,"y1":0.0,"x2":10.0,"y2":10.0}
{"type":"Circle","cx":3.0,"cy":4.0,"r":2.0}
{"type":"Arc","cx":0.0,"cy":0.0,"r":5.0,"start":10.0,"end":90.0}
{"type":"Point","x":1.0,"y":2.0}
```

错误响应统一为 `{"error":"..."}`（HTTP 400）。

### 启动与调用示例

```bash
# 启动服务（默认 127.0.0.1:3030）
cargo run --bin a11cad-http
# 指定地址
cargo run --bin a11cad-http -- 127.0.0.1:8080
```

```bash
# 新建图纸
curl -X POST http://127.0.0.1:3030/api/documents
# 加一条线（假设返回的 id 为 0）
curl -X POST http://127.0.0.1:3030/api/documents/0/modelspace \
  -H 'Content-Type: application/json' \
  -d '{"type":"Line","x1":0,"y1":0,"x2":10,"y2":10}'
# 另存为 DXF
curl -X POST http://127.0.0.1:3030/api/documents/0/saveas \
  -H 'Content-Type: application/json' \
  -d '{"path":"C:/temp/drawing.dxf"}'
# 查看图元
curl http://127.0.0.1:3030/api/documents/0/modelspace
```

## 与 LibreCAD / AutoCAD 的关系与许可

- 本项目**不是** LibreCAD 或 Autodesk AutoCAD 的官方项目，也不使用其商标对外宣传；
- 本项目从公开规范和黑盒观察独立实现，不复制任何一方的源码；
- 本项目许可：MIT（全文见 [LICENSE](LICENSE)）；
- 不引入与 MIT 不兼容的依赖或代码片段（例如 GPL 授权的代码）。

## 与 A11 的关系

`a11cad` 是 A11 工具链的一部分。命名与包名规划：

- 计划仓库：`https://github.com/liuyuan77/a11cad`
- 计划 crate 名：`a11cad`（当前未发布到 crates.io，且 `publish = false`）

A11 以外部进程方式调用本程序，不链接其代码。

## 目录结构

```text
a11cad/
├── Cargo.toml                    # [workspace] 清单 + 公共依赖
├── LICENSE                       # MIT License 全文
├── .gitignore
├── README.md
├── docs/
│   ├── OBJECT_MODEL.md             # VB 对象模型清单 + §0.5 六参数矩阵几何表示（已验证）
│   ├── HTTP_API.md                # HTTP 接口详细说明（VBA 对象模型映射 + 示例）
│   └── AutoCAD_Users_Guide_EN.pdf # Autodesk 官方用户指南（黑盒规格参考）
├── crates/
│   └── a11cad/                   # 核心 crate
│       ├── Cargo.toml            # [lib] + [[bin]] ×3
│       ├── build.rs              # tauri-build
│       ├── tauri.conf.json       # Tauri 2 窗口配置
│       ├── icons/icon.ico        # Windows 应用图标（唯一例外，非窗口内图标）
│       ├── dist/index.html       # Tauri 前端页面
│       ├── dist/icons/*.svg      # 窗口内图标（全部 SVG，自行绘制）
│       └── src/
│           ├── lib.rs            # 核心库入口（三个入口共用）
│           ├── main.rs           # CLI 入口
│           ├── gui.rs            # GUI 入口（Tauri command 薄封装 + rfd 对话框）
│           ├── http.rs           # HTTP 服务入口（axum）
│           ├── api/mod.rs        # REST 路由（对象模型映射 + /api/command）
│           ├── objects/mod.rs    # 对象模型层（唯一真源）：句柄 + 对象方法
│           ├── command/mod.rs    # 命令薄编码：Command 枚举、execute 委派、别名、文本解析
│           ├── shell/mod.rs      # 交互式命令行状态机 + .scr 脚本执行器
│           ├── document/mod.rs   # 文档存储：多文档、脏标记、新建/打开/保存、实体增删改
│           ├── entity/mod.rs     # 2D 几何实体（点/线/圆/圆弧，serde 支持）+ 矩阵内核导出
│           ├── entity/num.rs     # 数值层：Const<N> 零大小类型 + Num trait
│           ├── entity/shap.rs    # 六参数行向量矩阵 + 元素别名 + Entity 互转
│           ├── angle.rs          # 角度类（弧度、度、归一化、运算符重载）
│           ├── dxf/mod.rs        # DXF R12 最小读写（ENTITIES 段）
│           └── io/mod.rs         # PDF / SVG 导出骨架
└── examples/
    └── README.md                 # 示例说明（占位）
```

三个入口（CLI / GUI / HTTP）共用 `lib.rs`，与 A11 的 `infodev` crate 同构；GUI 用 Tauri 2，与 A11 的 `nvwa` 同构。

外部依赖（相邻目录）：`E:\source\a11-id` —— 独立 MIT crate，提供与 A11 同构的 ID 类型；A11 段 `0x0000~0x0013` 保持原值，a11cad 专用段 `0x1000~0x1006`（Plans/Plan/Block/Point/Line/Circle/Arc）。**目前仅 a11cad 通过 path 依赖引入；A11 仓库保持原状、未改动、未依赖此库。**

## 开发环境（MSVC 路线）

本项目的工具链路线为 **MSVC**（`x86_64-pc-windows-msvc`），链接器来自 Visual Studio Build Tools 的 C++ 构建工具。

- 本项目**不写 C++ 代码**，只借用其中的链接器 `link.exe` 与 Windows SDK；
- **不依赖**本机遗留的 MSYS2 / `ucrt64` 目录（不可信）；
- 外部依赖均为纯 Rust：Tauri 2（GUI）、axum / tokio（HTTP）、rfd（文件对话框）、serde，无需 OCCT / Qt 等 C++ 生态。

已验证环境：

- rustup 1.29.3；rustc / cargo 1.100.1，默认目标 `x86_64-pc-windows-msvc`；
- Visual Studio Build Tools 2022（MSVC 14.44）+ Windows SDK 10.0.26100.0。

依赖加速：本机 `~/.cargo/config.toml` 配置了 rsproxy 稀疏镜像（crates.io 直连在国内较慢）。

常用命令（在 workspace 根目录执行）：

```bash
cargo check                       # 类型检查
cargo build                       # 调试构建
cargo build --release             # 发布构建
cargo run --bin a11cad            # 运行 CLI
cargo run --bin a11cad-gui        # 运行 GUI 入口
cargo run --bin a11cad-http       # 运行 HTTP 服务入口
```

产物：`target/debug/a11cad.exe`（CLI）、`target/debug/a11cad-gui.exe`（Tauri GUI，含 WebView2 绑定）、`target/debug/a11cad-http.exe`（HTTP 服务）。
验证（`cargo check --workspace --all-targets`、`cargo test --workspace`、`cargo build --workspace` 均通过）：
- 3 个单元测试通过：DXF R12 写入/读取往返、文档保存/加载往返、HTTP 路由构建；
- 11 个内联 SVG 图标引用全部匹配；7 个前后端 Tauri 命令一一对应。
注：仅完成编译与单元测试验证，**未运行**这些程序。

在新机器上搭建环境：

1. 安装 **Visual Studio Build Tools**，工作负载勾选"使用 C++ 的桌面开发"，获得 MSVC 链接器与 Windows SDK；
2. 安装 **rustup**（官方安装器），默认 target 即 `x86_64-pc-windows-msvc`；
3. 验证 `rustc --version`、`cargo --version` 能正常输出。

## 贡献

欢迎提出问题、设计建议或实现补丁。提交代码前请确认：

1. 实现基于公开规范与黑盒观察，不引入 GPL 或其他未经授权的源码；
2. 不引入与 MIT 不兼容的依赖；
3. 不复制可识别的表达（文案、图标、注释、UI 细节）；窗口内图标一律使用自行绘制的 SVG。

## 免责声明

本项目按"现状"（AS IS）提供，不提供任何明示或暗示担保。详见 [LICENSE](LICENSE)（MIT License）。
