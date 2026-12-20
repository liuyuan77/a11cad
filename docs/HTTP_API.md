# a11cad HTTP 接口详细说明

> 结合公开的 AutoCAD VBA / ActiveX 对象模型，说明 `a11cad-http` 暴露的 REST 端点。
> 本文描述的是**当前已实现**的行为（对应 `src/api/mod.rs`、`src/document/mod.rs`、`src/entity/mod.rs`），不是设计愿景。

## 1. 定位与边界

`a11cad-http` 是一个独立进程，把核心库的文档与图元能力以本地 REST 接口暴露出来，供 A11 工具链、脚本、VBA 宏或其他服务调用。

- **它是什么**：驱动 a11cad 自身文档模型的 HTTP 桥接服务；一个进程持有一组内存中的图纸，通过 HTTP 请求新建、打开、保存、增删图元。
- **它不是**：不是 AutoCAD 的 COM 组件，不能操纵 AutoCAD 进程，不提供 VBA 类型库，也不宣称与 AutoCAD 的 VBA API 二进制或源码兼容。
- **合规边界**：只借鉴公开 VBA 对象模型的**功能分层思想**（谁拥有谁、操作按什么顺序组织）。路径命名、JSON 结构、错误格式、实现代码全部自行设计；不复制任何受版权保护的表达。项目为 MIT 许可。
- **状态模型**：文档状态只存在于服务进程内存中。服务重启后图纸列表清空，需要重新打开 DXF 文件。
- **文档 id**：使用独立 MIT 库 `a11-id` 的 `Id` 类型（kind = `Plan`，`0x1001`，a11cad 专用隔离段），线上形状为 base64 字符串，与 A11 生态同一 wire 口径。id 稳定，删除文档不会引起其他文档 id 变化。

### 为什么用 HTTP 而不是 COM / VBA 直连

| 维度 | AutoCAD COM / VBA（进程内或 ROT） | a11cad HTTP 桥接 |
|---|---|---|
| 运行位置 | 必须在本机 AutoCAD 进程内或经 ROT 连接 | 独立进程，本地或可信网络均可（默认仅回环） |
| 语言耦合 | COM 自动化类型，VBA/VB/.NET 友好 | 任何能发 HTTP + JSON 的语言 |
| 部署 | 依赖 AutoCAD 安装与 VBA 组件 | 只需一个 `a11cad-http.exe` |
| 调试 | 需要宿主进程与 IDE | curl / PowerShell 直接试 |
| 类型 | 强类型实体对象、事件、事务 | JSON 值、无事件、无事务 |
| 性能 | 进程内调用开销低 | 每次调用有 HTTP 序列化开销 |
| 适用 | 原生 AutoCAD 宏 | A11 工具链集成、跨语言脚本、无 AutoCAD 环境 |

结论：**需要 AutoCAD 原生宏**才用 COM；**需要独立 CAD 能力接入工具链**用 HTTP。两者不互斥。

---

## 2. 对象模型对照

公开的 AutoCAD ActiveX/VBA 对象层次为 `Application → Documents → Document → ModelSpace → Entity`。a11cad 按相同层次组织端点，但用 REST 资源表达：

```text
Application                     GET  /api/version
                                GET  /api/application
└── Documents（集合）            GET  /api/documents
    ├── Documents.Add           POST /api/documents
    ├── Documents.Open          POST /api/documents/open
    ├── Documents.Item(id)      GET  /api/documents/{id}
    ├── 全部保存                POST /api/documents/saveall
    └── Document（对象）        /api/documents/{id}
        ├── Activate            POST /api/documents/{id}/activate
        ├── Save                POST /api/documents/{id}/save
        ├── SaveAs              POST /api/documents/{id}/saveas
        ├── Close               DELETE /api/documents/{id}
        └── ModelSpace（集合）  GET  /api/documents/{id}/modelspace
            ├── AddLine/AddCircle/AddArc/AddPoint
            │                   POST /api/documents/{id}/modelspace
            ├── Item(index)     GET  /api/documents/{id}/modelspace/{index}
            └── Entity.Delete   DELETE /api/documents/{id}/modelspace/{index}
```

### 详细映射表

| VBA / ActiveX 概念 | HTTP 端点 | 映射说明与差异 |
|---|---|---|
| `Application.Version` | `GET /api/version` | 返回产品名与版本字符串（来自 `Cargo.toml`，当前 `0.1.0`） |
| `Application.ActiveDocument` | `GET /api/application` | 响应中的 `active_document` 字段；无活动图纸时为 `null` |
| `Application.Documents` | `GET /api/documents` | 返回文档摘要数组；`Documents.Count` 即数组长度 |
| `Documents.Add` | `POST /api/documents` | 创建空图纸并自动设为活动，返回摘要（含新 `id`） |
| `Documents.Open` | `POST /api/documents/open` | 请求体 `{"path":"..."}`，服务端读取 DXF，返回摘要 |
| `Documents.Item(id)` | `GET /api/documents/{id}` | `id` 为 base64 字符串（也接受十进制串），见 §3.3 |
| `Document.Activate` | `POST /api/documents/{id}/activate` | 把指定图纸设为活动图纸 |
| `Document.Save` | `POST /api/documents/{id}/save` | 写回已有路径；未保存过的图纸会报错，需先 `SaveAs` |
| `Document.SaveAs` | `POST /api/documents/{id}/saveas` | 请求体 `{"path":"..."}`，覆盖写指定文件 |
| `Document.Close` | `DELETE /api/documents/{id}` | 成功返回 204，无响应体 |
| `Document.Name` / `Path` / `Saved` | `DocumentInfo.name` / `path` / `dirty` | `dirty` 是 `Saved` 的反义；`path` 未保存时为 `null` |
| `Document.ModelSpace` | `GET /api/documents/{id}/modelspace` | 返回图元数组；`ModelSpace.Count` 即数组长度 |
| `ModelSpace.AddLine` 等 | `POST /api/documents/{id}/modelspace` | 用统一端点 + 图元 JSON 的 `type` 字段区分，见 §5 |
| `ModelSpace.Item(index)` | `GET /api/documents/{id}/modelspace/{index}` | 返回单个图元 JSON |
| `Entity.Delete` | `DELETE /api/documents/{id}/modelspace/{index}` | 删除图元，返回更新后的图纸摘要 |
| 遍历 `Documents` 逐个 `Save` | `POST /api/documents/saveall` | 一步完成；只保存有路径且 `dirty` 的图纸 |
| `Application.Quit` | 无 | 由进程管理（Ctrl+C / 结束进程）控制 |
| `SendCommand`（命令式入口） | `POST /api/command` | 命令式统一入口，与 CLI / GUI / shell 共用对象方法，见 §3.5 / §3.6 |
| 图层 / 块 / 选择集 / 标注 / Undo / 事件 / 系统变量 | 未实现 | 见 §8 限制清单 |

> VBA 的 `ThisDrawing` 等价于"当前活动文档"：在本接口中先调 `GET /api/application` 读取 `active_document.id`，再以该 `id` 拼后续路径。

---

## 3. 通用约定

### 3.1 启动服务

```bash
cargo run --bin a11cad-http                    # 默认 127.0.0.1:3030
cargo run --bin a11cad-http -- 127.0.0.1:8080  # 指定地址
a11cad-http.exe --help                        # 查看端点概览
```

默认只绑定回环地址 `127.0.0.1`，不对外网卡开放。接口**无鉴权、无 TLS**：若显式绑定到非回环地址，应自行置于可信网络或反向代理之后。

### 3.2 请求与响应

- 请求体为 JSON 时需带 `Content-Type: application/json`；无请求体的 POST 直接发送空内容。
- 正常响应为 JSON（关闭文档为 204 无体）；所有业务错误统一为 HTTP 400 + `{"error":"错误信息"}`。
- 当前**不区分** 404 / 409 等状态码：文档不存在、图元越界、文件读写失败、未保存过就保存，一律 400。
- 所有请求在同一个 `Arc<Mutex<DocumentManager>>` 上串行执行；并发请求会被互斥锁排队，不会出现半写状态。

### 3.3 `id` 与 `index` 的语义（重要）

- **文档 `id`** 使用独立库 `a11-id` 的 `Id`（kind = `Plan`，`0x1001`）：i64 位编码，线上形状为 base64 字符串（如 `6AMAAAAAARA=`），服务端也接受十进制串。
- `id` 由服务进程内的时间发号器生成，**稳定且唯一**：关闭任何文档都不会导致其他文档的 id 变化，客户端可以长期持有 id 引用。
- **URL 编码**：标准 base64 可能含 `/`、`+`、`=`。放进 URL 路径前必须 percent-encode（`/` → `%2F`，`+` → `%2B`），否则 `/` 会被当成路径分隔符；十进制串口径无此问题。
- **图元 `index`** 仍是图元数组下标，从 0 开始；删除图元后其后图元的 index 会前移。下标越界返回 400。
- 两类标识的失败都通过 §7 的 400 错误报告。

### 3.4 脏标记与保存范围

- `POST .../modelspace` 添加图元、`DELETE .../modelspace/{index}` 删除图元都会把图纸标记为 `dirty: true`。
- 保存成功（`save` / `saveas` / `saveall`）后 `dirty` 变回 `false`。
- `saveall` 只处理"有磁盘路径且 dirty"的图纸；**从未保存过的新图纸会被跳过**，需逐个 `saveas`。响应返回实际保存的图纸名数组。
- 保存格式为最小 DXF R12（`AC1009`），仅含 `ENTITIES` 段；图层固定为 `0`，Z 坐标写 `0.0`。打开 DXF 时其他图元会被跳过而不报错。

### 3.5 对象模型是唯一真源

本接口与整个 a11cad 的设计核心是：**以公开的 VB / ActiveX 对象模型定义对象（结构体），对象的增删改查就是它自己的方法；命令、HTTP、GUI 都只是"在某个对象上调某方法"的编码。**

对象层次与对应方法（`src/objects/mod.rs`，句柄链式）：

| 对象 | 方法 | 本接口中的体现 |
|---|---|---|
| `Application` | `documents()` / `active_document()` / `active_info()` | `GET /api/application` |
| `Documents` | `add()` / `open()` / `item(id)` / `count()` / `save_all()` | `/api/documents` 集合端点 |
| `Document` | `save()` / `save_as()` / `close()` / `activate()` / `modelspace()` | `/api/documents/{id}` 端点 |
| `ModelSpace` | `add_line()` / `add_circle()` / `add_arc()` / `add_point()` / `item(index)` / `entities()` | `/modelspace` 端点 |
| `Entity` | `get()` / `modify()` / `delete()` | `/modelspace/{index}` 端点 |

- 查询端点（如 `GET /api/documents`）直接读对象句柄；增删改端点把请求编码成 `Command`，经 `execute` 委派给对象方法。两者共用同一对象真源，不重复实现语义。
- Rust 里对象存储在 `DocumentManager` 中，方法通过持有 `&mut DocumentManager` 的**句柄**调用；导航方法消费 self 传递借用，因此可写 `app.documents().add().modelspace().add_line(...)`。

### 3.6 统一命令层与 `POST /api/command`

命令层（`src/command/mod.rs`）是对象方法的**薄编码**：所有"命令式"入口——CLI 单条命令、`a11cad shell` 交互命令行、`.scr` 脚本、GUI 命令面板与下面的 HTTP 命令端点——都转调同一个 `execute`，由它定位对象并调用对象方法。回显文案、参数校验只存在一份。

- 命令名（`NEW` / `OPEN` / `LINE` / `CIRCLE` / `SAVE` 等）借鉴自公开的命令式 CAD 惯例，属功能性事实；路径与 JSON 为自行设计，符合 Clean Room / MIT 边界。
- 支持别名：`L`→LINE、`C` / `CI`→CIRCLE、`A`→ARC、`PO`→POINT、`S`→SAVE、`SA`→SAVEAS、`N`→NEW、`OP`→OPEN、`LS`→LISTDOCS、`LE`→LISTENTITIES、`V`→VERSION。
- **交互式命令行**：`a11cad shell` 输入 `LINE` 后逐项提示坐标，空行取消当前命令；`a11cad script xxx.scr` 逐行执行（空行与 `;` 注释跳过）。

`POST /api/command` 对应 VBA 的 `SendCommand`，但用结构化 JSON 表达。请求体二选一：

```json
// 结构化命令（推荐）：cmd 字段为命令枚举
{"command": {"cmd": "Line", "x1": 0, "y1": 0, "x2": 10, "y2": 10}}

// 文本命令：与 CLI 输入框同一语法
{"text": "L 0 0 10 10"}
```

响应为统一命令结果：

```json
{"text": "已添加直线 (0, 0) - (10, 10)", "data": null}
```

- `text` 是给人看的回显文本；`data` 是结构化结果（如 `ListDocs` 返回文档数组、`AddEntity` 返回更新后的图纸摘要），视命令而定可能为 `null`。
- 业务错误（未知命令、参数错误、无活动图纸、id 不存在等）统一按 §7 返回 400。
- 文档类命令在工作流上等价于对应的 REST 端点：`{"cmd":"New"}` ≡ `POST /api/documents`，`{"cmd":"SaveAll"}` ≡ `POST /api/documents/saveall`。REST 端点适合资源化调用，命令端点适合脚本化/批量与跨入口复用。

---

## 4. 端点详解

### 4.1 Application

#### `GET /api/version`

对应 `Application.Version`。无请求体。

```json
{"product":"a11cad","version":"0.1.0"}
```

#### `GET /api/application`

对应 `Application.ActiveDocument` + 产品信息。无请求体。

```json
{
  "product": "a11cad",
  "version": "0.1.0",
  "active_document": {
    "id": "6AMAAAAAARA=",
    "name": "未命名-1",
    "path": null,
    "dirty": false,
    "entity_count": 2
  }
}
```

`active_document` 为 `null` 表示当前没有图纸（服务刚启动、或关闭了最后一张）。

### 4.2 Documents 集合

#### `GET /api/documents`

对应 `Documents` 集合 / `Documents.Count`。返回所有图纸摘要，按创建顺序排列：

```json
[
  {"id":"6AMAAAAAARA=","name":"未命名-1","path":null,"dirty":true,"entity_count":2},
  {"id":"6QMAAAAAFAA=","name":"sample.dxf","path":"C:/temp/sample.dxf","dirty":false,"entity_count":5}
]
```

`DocumentInfo` 字段说明：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | 字符串 | 稳定 id（base64），用于后续路径 |
| `name` | 字符串 | 显示名；未保存过为 `未命名-N` |
| `path` | 字符串或 `null` | 磁盘路径；未保存过为 `null` |
| `dirty` | 布尔 | 是否有未保存修改 |
| `entity_count` | 整数 | 模型空间图元数量 |

#### `POST /api/documents`

对应 `Documents.Add`。无请求体。新建空图纸并设为活动，返回其 `DocumentInfo`：

```json
{"id":"6gMAAAAAFAA=","name":"未命名-2","path":null,"dirty":false,"entity_count":0}
```

#### `POST /api/documents/open`

对应 `Documents.Open`。请求体：

```json
{"path":"C:/temp/sample.dxf"}
```

返回新打开图纸的 `DocumentInfo`（`dirty: false`，`entity_count` 为解析出的图元数）。新图纸追加到列表末尾并设为活动。文件不存在、读失败或路径非法时返回 400：

```json
{"error":"读取 DXF 失败（C:/temp/sample.dxf）：..."}
```

> 路径由服务端进程解析，使用服务端所在机器的文件系统；相对路径相对于服务进程的工作目录。建议使用绝对路径并统一使用 `/` 或转义后的 `\`。

#### `POST /api/documents/saveall`

对应"遍历 Documents 逐个 Save"。无请求体。返回实际保存成功的图纸名数组：

```json
["drawing.dxf","sample.dxf"]
```

返回的是**保存后**的图纸名（即路径中的文件名）。未保存过的新图纸（无路径）被跳过，不会出现在数组中；若某张图纸写盘失败，整个请求返回 400。

### 4.3 Document 对象

以下端点均以 `/api/documents/{id}` 为基础，`id` 必须是当前存在的文档 id（base64 字符串或十进制串）。

#### `GET /api/documents/{id}`

对应 `Documents.Item(id)` / 读取 `Document` 基本属性。返回该文档的 `DocumentInfo`。

#### `POST /api/documents/{id}/activate`

对应 `Document.Activate`。无请求体。把该图纸设为活动，返回更新后的 `DocumentInfo`。

#### `POST /api/documents/{id}/save`

对应 `Document.Save`。无请求体。写回已有路径，返回更新后的 `DocumentInfo`（`dirty: false`）。若图纸从未保存过，返回 400：

```json
{"error":"图纸「未命名-1」尚未保存过，请使用「另存为」"}
```

#### `POST /api/documents/{id}/saveas`

对应 `Document.SaveAs`。请求体：

```json
{"path":"C:/temp/drawing.dxf"}
```

覆盖写指定路径，随后更新文档的 `path` 与 `name`，清除 `dirty`，返回更新后的 `DocumentInfo`。

#### `DELETE /api/documents/{id}`

对应 `Document.Close`。无请求体，成功返回 **204 No Content**（无响应体）。关闭后其他文档的 id 保持不变。

### 4.4 ModelSpace 集合与 Entity 对象

#### `GET /api/documents/{id}/modelspace`

对应 `Document.ModelSpace` / `ModelSpace.Count`。返回图元 JSON 数组，顺序即添加顺序：

```json
[
  {"type":"Point","x":1.0,"y":2.0},
  {"type":"Line","x1":0.0,"y1":0.0,"x2":10.0,"y2":10.0},
  {"type":"Circle","cx":3.0,"cy":4.0,"r":2.0},
  {"type":"Arc","cx":0.0,"cy":0.0,"r":5.0,"start":10.0,"end":90.0}
]
```

#### `POST /api/documents/{id}/modelspace`

对应 `ModelSpace.AddLine` / `AddCircle` / `AddArc` / `AddPoint`。请求体为一个图元 JSON（见 §5），例如：

```json
{"type":"Line","x1":0,"y1":0,"x2":10,"y2":10}
```

返回**更新后的文档摘要**（不是新图元，也没有新图元的 index）：

```json
{"id":"6AMAAAAAARA=","name":"未命名-1","path":null,"dirty":true,"entity_count":1}
```

若要知道新图元的 index，用添加前的 `entity_count` 推断（追加到末尾），或添加后 `GET .../modelspace` 取最后一个。不合法的 `type` 或缺少字段会由 serde 返回 400。

#### `GET /api/documents/{id}/modelspace/{index}`

对应 `ModelSpace.Item(index)`。返回单个图元 JSON，例如：

```json
{"type":"Circle","cx":3.0,"cy":4.0,"r":2.0}
```

下标越界返回 400：`{"error":"图元下标 9 越界"}`。

#### `DELETE /api/documents/{id}/modelspace/{index}`

对应 `Entity.Delete`。无请求体。删除成功并标记 `dirty`，返回更新后的文档摘要（含新的 `entity_count`）。下标越界返回 400。

### 4.5 统一命令端点

#### `POST /api/command`

对应 VBA `SendCommand`，但与 CLI / GUI / shell 共用同一命令语义（见 §3.6），最终都委派给对象方法（见 §3.5）。请求体二选一：

**方式 A · 结构化命令**（`command` 字段，推荐）

```json
{"command": {"cmd": "New"}}
{"command": {"cmd": "Line", "x1": 0, "y1": 0, "x2": 10, "y2": 10}}
{"command": {"cmd": "SaveAs", "id": null, "path": "C:/temp/a.dxf"}}
```

`cmd` 取值即 `Command` 枚举的变体名（大小写按 serde 默认，如 `New`/`Line`/`SaveAll`/`ListDocs`）。涉及 id 的字段用 base64 字符串或十进制串；`id` 省略/为 `null` 时作用于**活动图纸**。

**方式 B · 文本命令**（`text` 字段，与 CLI 输入同语法）

```json
{"text": "L 0 0 10 10"}
{"text": "OPEN C:/temp/a.dxf"}
```

响应：

```json
{"text": "已添加直线 (0, 0) - (10, 10)", "data": null}
```

`data` 视命令而定：`ListDocs` 返回文档摘要数组，`ListEntities` 返回图元数组，`AddEntity` / `DeleteEntity` / `Save` 等返回更新后的图纸摘要，`New` / `Open` 返回新图纸摘要；无结构化结果的命令为 `null`。

示例：新建 → 画线 → 列出 → 另存

```bash
curl -X POST http://127.0.0.1:3030/api/command -H 'Content-Type: application/json' \
  -d '{"command":{"cmd":"New"}}'
curl -X POST http://127.0.0.1:3030/api/command -H 'Content-Type: application/json' \
  -d '{"text":"L 0 0 10 10"}'
curl -X POST http://127.0.0.1:3030/api/command -H 'Content-Type: application/json' \
  -d '{"command":{"cmd":"ListEntities","id":null}}'
```

---

## 5. 图元 JSON 格式

实体使用 serde 的**内部标记** `type` 区分类型。字段与 DXF R12 组码的对应关系如下：

| 类型 | 字段 | 类型 | DXF 组码 | 说明 |
|---|---|---|---|---|
| `Point` | `x`, `y` | 浮点 | 10 / 20 | Z 恒为 0.0 |
| `Line` | `x1`, `y1`, `x2`, `y2` | 浮点 | 10/20、11/21 | 起点与终点 |
| `Circle` | `cx`, `cy`, `r` | 浮点 | 10/20、40 | 圆心与半径 |
| `Arc` | `cx`, `cy`, `r`, `start`, `end` | 浮点 | 10/20、40、50/51 | 起止角，**单位为度**，逆时针 |

完整示例：

```json
{"type":"Point","x":1.0,"y":2.0}
{"type":"Line","x1":0.0,"y1":0.0,"x2":10.0,"y2":10.0}
{"type":"Circle","cx":3.0,"cy":4.0,"r":2.0}
{"type":"Arc","cx":0.0,"cy":0.0,"r":5.0,"start":10.0,"end":90.0}
```

> 字段名以代码为准：圆弧是 `start` / `end`，不要写成 `start_angle` / `end_angle`。角度按 DXF 组码 50/51 原样读写，不做弧度转换。

---

## 6. 调用示例

### 6.1 curl：从新建到保存的完整流程

```bash
BASE=http://127.0.0.1:3030
ID='6AMAAAAAARA='   # 新建图纸返回的 id（base64 字符串）

# 1) 新建图纸（记下响应里的 id）
curl -X POST $BASE/api/documents

# 2) 画一条线、一个圆
curl -X POST $BASE/api/documents/$ID/modelspace \
  -H 'Content-Type: application/json' \
  -d '{"type":"Line","x1":0,"y1":0,"x2":10,"y2":10}'
curl -X POST $BASE/api/documents/$ID/modelspace \
  -H 'Content-Type: application/json' \
  -d '{"type":"Circle","cx":3,"cy":4,"r":2}'

# 3) 另存为 DXF（首次保存必须走 saveas）
curl -X POST $BASE/api/documents/$ID/saveas \
  -H 'Content-Type: application/json' \
  -d '{"path":"C:/temp/drawing.dxf"}'

# 4) 查看图元 / 单个图元
curl $BASE/api/documents/$ID/modelspace
curl $BASE/api/documents/$ID/modelspace/0

# 5) 删除第 0 个图元后保存
curl -X DELETE $BASE/api/documents/$ID/modelspace/0
curl -X POST $BASE/api/documents/$ID/save

# 6) 打开已有 DXF，再全部保存
curl -X POST $BASE/api/documents/open \
  -H 'Content-Type: application/json' \
  -d '{"path":"C:/temp/drawing.dxf"}'
curl -X POST $BASE/api/documents/saveall
```

> 示例 id 不含 `/` 或 `+`，可直接拼 URL。真实 id 若含这些字符，需按 §3.3 做 percent-encode。

### 6.2 PowerShell（A11 工具链常用）

```powershell
$base = 'http://127.0.0.1:3030'
$doc  = Invoke-RestMethod -Method Post "$base/api/documents"
$id   = $doc.id
# 若 id 含 / 或 +，先做 URL 编码（十进制串口径可跳过）
$idEnc = [System.Uri]::EscapeDataString($id)

$body = '{"type":"Line","x1":0,"y1":0,"x2":10,"y2":10}'
Invoke-RestMethod -Method Post "$base/api/documents/$idEnc/modelspace" `
  -ContentType 'application/json' -Body $body

Invoke-RestMethod -Method Post "$base/api/documents/$idEnc/saveas" `
  -ContentType 'application/json' -Body '{"path":"C:/temp/from_ps.dxf"}'

Invoke-RestMethod "$base/api/documents/$idEnc/modelspace" | ConvertTo-Json -Depth 5
```

### 6.3 VBA 宏通过 HTTP 桥接调用

Windows 自带 `MSXML2.XMLHTTP`，VBA 无需额外引用即可调用。下例演示"新建图纸 → 画一条线 → 另存为"，对应 AutoCAD VBA 中 `Documents.Add → ModelSpace.AddLine → Document.SaveAs` 的操作顺序：

```vb
Sub A11CadDemo()
    Dim base As String
    base = "http://127.0.0.1:3030"

    Dim xhr As Object
    Set xhr = CreateObject("MSXML2.XMLHTTP")

    ' Documents.Add —— 返回文本中含有 "id":"6AMAAAAAARA="
    xhr.Open "POST", base & "/api/documents", False
    xhr.setRequestHeader "Content-Type", "application/json"
    xhr.Send
    Debug.Print xhr.responseText

    ' ModelSpace.AddLine（id 取自上一步响应；含 / 或 + 时需先 URL 编码）
    xhr.Open "POST", base & "/api/documents/6AMAAAAAARA=/modelspace", False
    xhr.setRequestHeader "Content-Type", "application/json"
    xhr.Send "{""type"":""Line"",""x1"":0,""y1"":0,""x2"":10,""y2"":10}"
    Debug.Print xhr.responseText

    ' Document.SaveAs
    xhr.Open "POST", base & "/api/documents/6AMAAAAAARA=/saveas", False
    xhr.setRequestHeader "Content-Type", "application/json"
    xhr.Send "{""path"":""C:/temp/from_vba.dxf""}"
    Debug.Print xhr.responseText
End Sub
```

说明：

- 示例中 id 硬编码为 `6AMAAAAAARA=`，仅用于演示；实际应先解析 `Documents.Add` 返回的 JSON 里的 `id`。VBA 无原生 JSON 解析，可用字符串提取或引入 JSON 解析库。
- 真实 id 若含 `/` 或 `+`，拼 URL 前需 percent-encode（VBA 可用 `WorksheetFunction.EncodeURL` 或 `Application.EncodeURL`）。
- `xhr.Send` 对无请求体的 POST 可以直接省略参数（如上）。
- 对 VBA 而言这是**跨进程调用**：返回的是 JSON 文本，不是 `AcadDocument` 对象，因此不能像 COM 那样继续用 `Set doc = ...` 持有对象引用；后续所有操作都靠 `id` 重新定位。

---

## 7. 错误响应

所有错误都是 HTTP 400，响应体固定为：

```json
{"error":"图纸 id 4097:1000 不存在"}
```

常见错误场景：

| 场景 | `error` 内容（示例） |
|---|---|
| 文档 id 不存在 | `图纸 id 4097:1000 不存在`（`Id` 的 Display 为 `kind:time`） |
| 图元下标越界 | `图元下标 9 越界` |
| 未保存过就 `save` | `图纸「未命名-1」尚未保存过，请使用「另存为」` |
| 打开不存在的文件 | `读取 DXF 失败（...）：...` |
| 保存路径不可写 | `保存 DXF 失败（...）：...` |
| 图元 JSON 不合法 | serde 生成的解析错误信息 |

客户端应同时检查 HTTP 状态码和 `error` 字段；不要假设 2xx 之外还有其他细分状态码。

---

## 8. 限制与未实现项

以下能力在 AutoCAD VBA 对象模型里存在，但当前 HTTP 接口**未提供**：

- **实体对象语义**：没有句柄（Handle）、图层、颜色、线型、扩展数据；实体只能整体替换/删除，不能通过属性修改。
- **事务与撤销**：无 `StartUndoMark` / `EndUndoMark`，无 Undo 栈；误删无法回滚。
- **事件**：无 `ObjectAdded` / `ObjectErased` / `BeginSave` 等通知；需要轮询端点观察变化。
- **选择集 / 视图 / 用户交互**：无 `SelectionSets`、无缩放平移、无 `GetPoint` 之类交互命令。
- **其他图纸对象**：图层表、块表、标注、文字、填充、样条、多段线均未实现；打开 DXF 时这些图元被跳过。
- **图纸空间**：只有模型空间，没有图纸空间（PaperSpace）与布局。
- **认证与安全**：无鉴权、无 TLS、无请求大小限制；默认仅回环监听。
- **持久化**：进程内内存状态，重启即失效。
- **图元 index**：仍是数组下标，删除图元后其后 index 会前移；文档 id 则稳定不变。

后续按此顺序补齐：图元属性修改端点 → 图层语义 → 选择集与批量操作 → 更完整的 DXF 版本 → Undo/事务。

---

## 9. 实现位置与参考

| 内容 | 文件 |
|---|---|
| 共享 ID 类型（`Id` / `IdKind::Plan` 等 CAD kind） | `E:\source\a11-id`（独立 MIT crate） |
| 路由与请求处理 | `crates/a11cad/src/api/mod.rs` |
| 对象模型（唯一真源：句柄 + 对象方法） | `crates/a11cad/src/objects/mod.rs` |
| 命令薄编码（`Command` / `execute` 委派 / 别名 / 解析） | `crates/a11cad/src/command/mod.rs` |
| 交互式命令行与 `.scr` 脚本 | `crates/a11cad/src/shell/mod.rs` |
| 文档管理逻辑 | `crates/a11cad/src/document/mod.rs` |
| 图元数据结构 | `crates/a11cad/src/entity/mod.rs` |
| DXF R12 读写 | `crates/a11cad/src/dxf/mod.rs` |
| 服务入口与启动参数 | `crates/a11cad/src/http.rs` |
| 项目总览 | `README.md` |

公开参考资料（仅用于理解功能层次，不复制表达）：

- AutoCAD ActiveX/VBA 对象层次（Autodesk 官方帮助）：<https://help.autodesk.com/view/ACD/2026/ENU?guid=GUID-D4FF317D-16DA-42D8-8309-8260B7427E55>
- Application / Document / ModelSpace 对象条目（Autodesk 官方帮助）：
  - <https://help.autodesk.com/view/OARX/2024/ESP?guid=GUID-0225808C-8C91-407B-990C-15AB966FFFA8>
  - <https://help.autodesk.com/view/OARX/2026/PLK?guid=GUID-9216BFCD-D358-4FC6-B631-B52E6693D242>
  - <https://help.autodesk.com/view/OARX/2025/ENU?guid=GUID-5A488EA7-C843-4994-8D66-03B7745EC80D>
