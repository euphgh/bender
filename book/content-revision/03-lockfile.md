# 3. Lockfile 与依赖来源

## 3.1 文件格式

不引入新 Lockfile，不修改 Package Entry 的基本结构。Path Dependency 复用现有 `revision` 字段。

旧版（legacy）：

```yaml
packages:
  router:
    revision: null
    version: null
    source:
      Path: ip/router
    dependencies:
      - common_cells
```

新版（content-locked）：

```yaml
packages:
  router:
    revision: sha256-v1:8f21c9...   # 实际必须存完整 64 位 hex
    version: null
    source:
      Path: ip/router
    dependencies:
      - common_cells
```

## 3.2 字段语义

| 字段 | Git Dependency | Path Dependency |
| :--- | :--- | :--- |
| `revision` | Git Commit Hash | Content Revision（`sha256-v1:`） |
| `version` | 现有 SemVer 语义 | `null` |
| `source` | Git Repository | Local Package Path |
| `dependencies` | 现有行为 | 现有行为 |

Revision 必须按 **Locked Source 类型**解析。不得仅凭字符串长度判断类型
（Git 也支持 SHA-256 Object Format）。

不得产生语义不匹配的记录：

```yaml
# 错误：Git Source 配 Content Revision
revision: sha256-v1:...
source:
  Git: https://example.com/router.git
```

## 3.3 Revision 状态

| `revision` 值 | 状态 | 行为 |
| :--- | :--- | :--- |
| `null` | Unlocked（旧 Lockfile 或 Clone 开发态） | 普通模式警告并允许；严格模式拒绝 |
| 合法 `sha256-v1:` | Content Locked | 必须校验 |
| `sha256:` 或未知协议 | Unsupported | 拒绝 |
| 其他非法字符串 | Invalid | 拒绝 |

新增及处于授权更新范围内的 Path Dependency 必须具有有效 Content Revision，唯有 §3.15 定义的 Clone 显式解锁操作可以主动写入 `null`。范围外已有 Unlocked 可保留并警告，不得隐式迁移；详见 [04-cli](./04-cli.md) §4.3。`null` 本身不区分历史遗留与开发态，不新增字段。计算、解析或校验失败绝不得降级为 Unlocked。

## 3.4 Declared / Locked / Effective Source

实现必须区分三种来源：

| 概念 | 定义 |
| :--- | :--- |
| Declared Source | Manifest 中声明的依赖来源 |
| Locked Source | `Bender.lock` 中记录的来源 |
| Effective Source | 当前命令实际使用的来源（可能被 `Bender.local` 覆盖） |

三者不一定相同。实际内容计算按 **Effective Source 类型**选择 Revision 算法；
但 **Expected Revision 必须与 Locked Source 类型匹配**。

典型场景：

```text
Locked Source:    Git
Locked Revision:  Git Commit
Effective Source: Path
```

此时不得直接比较 Git Commit 与 Content Revision。

## 3.5 临时 Local Override

`Bender.local` 把 Git Dependency 临时替换为 Path，而 Lockfile 仍记录 Git Source 时：

- 必须识别 Effective 与 Locked 不一致；
- 不得把 Git Revision 解释为 Content Revision；
- 普通读取命令不得静默重写 Lockfile；
- 严格校验模式不得把该依赖报告为“已锁定且一致”；
- 普通开发模式保留 Bender 已有行为，但必须给出明确诊断。

建议在 Verification 结果中单独表达 `SourceMismatch`（见 [04-cli](./04-cli.md)）。

## 3.6 持久化 Override

用户通过合法操作明确把有效 Path Dependency 持久化到 Lockfile 时：

- 使用 Path Source；
- 计算 Content Revision；
- Lockfile 中 Source 与 Revision 类型匹配；
- 后续能够验证当前 Path 内容。

## 3.7 `Bender.local` 与 Revision 独立性

`Bender.local` 不参与独立 Content Revision 计算。
父 Package 的 Override 配置不得改变子 Package 自身的 Content Revision。
只有 Package 自身受管理内容变化时，其 Content Revision 才变化。

## 3.8 Snapshot 行为

### 3.8.1 基本原则

保留现有 Snapshot CLI 和面向 Git Dependency 的本地开发工作流。不新增普通 Path Dependency 的 Snapshot 更新入口；普通 Path 通过 Update 接受新 Revision。保留临时 Git 开发 Override 重新关联至 Git Source 的现有语义，不修改子 Package 自身的 Lockfile。

### 3.8.2 Path 子依赖的 Revision 维护

对于 Snapshot 创建或重新定位的 Path 子依赖，必须根据操作完成后的目标 Source 内容计算并记录 Content Revision，不得重置为 `null`，不得直接复用未经验证的旧值或本地开发目录的 Hash（本地内容可能不同于目标 Git Revision）。目标 Checkout 尚未物化时，必须先通过现有 Git 获取机制准备目标内容。无法获取目标内容或计算失败时，在写入 Lockfile 前终止。

### 3.8.3 Source 变更约束

Revision 更新本身不得改变 Source。允许原有 Snapshot 语义要求的 Git Source 转换及 Path 子依赖重新定位；除此之外不得无故修改 `source.Path`、Git URL 或其他来源信息。

### 3.8.4 更新范围

Snapshot 仅接受其原有操作范围内的状态变化。无关 Path Dependency 保留原锁定 Revision（包括已有 Unlocked `null`），不得隐式接受其内容变化。受影响 Path 的计算和必要检查必须在 Lockfile 写入前完成；前置检查失败不得提前持久化 Bender.local 等版本选择状态。缓存或临时 Checkout 副作用不要求回滚。

## 3.9 Lockfile 确定性与可移植性

### 3.9.1 确定性

相同依赖解析结果和相同 Path 内容应生成一致的 Lockfile 内容。不得因以下原因产生无意义变化：

- HashMap 遍历顺序；
- 并行 Revision 计算完成顺序；
- 文件系统遍历顺序；
- 当前时间、随机值；
- 临时文件路径。

优先复用 Bender 现有稳定序列化机制（`BTreeMap`、`serde_yaml_ng`）。

### 3.9.2 不引入绝对路径

Content Revision 逻辑不得把本地绝对路径写入 Revision 字符串或 Canonical Encoding。
更新 Revision 时不得额外改变 Bender 对依赖路径的现有表示。

### 3.9.3 可移植性前提

原“移动 Package 后 Revision 不变”的保证需补充前提：

> 当 Package 的全部受管理文件原始字节及规范化相对路径保持一致时，Content Revision 不变。

如果 `Bender.lock` 本身包含绝对路径，或移动后重新生成了不同内容的 Lockfile，Revision 可能变化。
这与“用 Lockfile 原始字节参与 Hash”的设计一致。

v1 不修改现有 Bender 的路径序列化协议，也不引入 Lockfile Semantic Hash。

### 3.9.4 无变化不重写

新旧 Lockfile 原始字节完全相同时跳过替换；只有 Path Revision 变化时不得引入无关格式调整。
如果现有 Bender 序列化无法保证这一点，记录具体限制，并优先避免新增模块引入更多不确定性。

## 3.10 写入安全

- 所有必要的依赖解析、目标内容准备、Content Revision 计算与范围外校验成功后，才允许写入；
- 任一必要计算或校验失败，整个更新在写入前失败，原 Lockfile 保持不变；
- 原子替换失败不得破坏已有 Lockfile；
- 临时文件 + 同目录原子 Rename；
- 复用 Bender 的文件锁/并发控制（`src/lock.rs` 的 `FsLock`）；
- 内容相同不修改文件内容或时间戳。

Lockfile 原子替换成功是锁定状态的提交点。之后的 Checkout 失败返回非零，但不自动回滚新 Lockfile，也不要求回滚已产生的缓存或 Checkout 副作用。完整的 Lockfile、Bender.local 与工作目录跨资源事务不属于 v1 范围。Snapshot 和 Clone 前置检查失败不得提前提交版本选择状态（§3.8、§3.15）。

> 当前 `write_lockfile()`（`src/lockfile.rs`）直接 `File::create`，不是原子写；
> `snapshot` 和 `clone` 绕过它直接写文件。Update、Snapshot、Clone 三个入口均须复用统一原子 Writer，见 [05-implementation](./05-implementation.md)。

## 3.11 Unlocked 与 Legacy 迁移

Path 的 `revision: null`（旧 Lockfile 或 Clone 开发态）：

- 普通模式允许使用并警告；
- 严格模式拒绝；
- 全量 `bender update` 锁定全部有效 Unlocked Path；选择性 Update 仅锁定授权范围内的 Unlocked Path，范围外保留并警告；Clone 开发态也适用相同规则；
- 读取 Lockfile 时不得自动迁移；
- 不得静默把 `null` 替换为计算值。

迁移不需要额外命令或配置文件。

## 3.12 多级依赖与子 Lockfile 独立性

依赖图 `A -> B -> C`，B、C 均为 Path：

```text
B/Bender.lock:  C -> c1
A/Bender.lock:  B -> b1, C -> c2
```

计算 B 的 Revision 只需要 `B/Bender.yml`、B 自有源文件/include、`B/Bender.lock`，
不需要读取 C 的源码，也不需要计算 C 的 Revision。因此 **Revision 计算不要求拓扑顺序**；
依赖解析仍需要处理依赖图。

C 变化后在 A 中 Update，A 的 Lock 可以记录 `C: c2`，而 B 自己的 Lock 仍是 `C: c1`。
这是合法状态：

- A 的 Lock 描述 A 当前实际使用的依赖；
- B 的 Lock 描述 B 作为 Root 时独立锁定的版本；
- B 的 Lock 不决定 A 的全局解析结果。

在 A 中校验时：

- 校验 B 的 Actual 是否为 `b1`；
- 校验 C 的 Actual 是否为 `c2`；
- B 的 Lock 作为 B 的内容参与 Hash；
- 不检查 B 的 Lock 中 `c1` 是否与 C 当前状态一致。

`register_dependencies_in_lockfile()`（`src/resolver.rs`）对 Path Source 不读取 `revision`，
这是正确的；Content Revision 不能当 Git hash 用。

## 3.13 循环依赖与内容自引用

不允许 `A -> B -> A`、`A -> B -> C -> A`。复用现有依赖图检查；若不能在写 Lockfile 前可靠检测，
增加 DFS/拓扑排序。建议错误：

```text
Error: cyclic package dependency detected.

Dependency cycle:
  package_a
    -> package_b
    -> package_c
    -> package_a
```

Engine 自身不得递归计算依赖 Package 的 Revision，因此不会引入 Hash 递归。
还必须确保不同 Package 不通过重叠的受管理文件集合形成隐式自引用，
例如子 Package 不得通过 Include Directory 收集父 Package 正在生成的 Lockfile。

## 3.14 与旧版 Bender 的兼容性

| 兼容类型 | 含义 |
| :--- | :--- |
| Format Compatibility | 旧版能否读取含 Content Revision 的 Lockfile |
| Semantic Compatibility | 旧版能否正确执行 Content Revision 校验 |

即使旧版能解析 `revision: sha256-v1:...`，也不代表能正确校验 Path Dependency。必须实测：

- 能否读取新格式；
- 是否忽略 Path Dependency 的 Revision；
- 是否在 Update 时把它重置为 `null`；
- 是否错误地当 Git Revision 使用。

不得把 YAML 格式兼容等同于行为兼容。依赖 Content Revision 的工程必须使用支持该功能的 Bender 版本。Q9 属于发布验证风险：在发布前使用上一版二进制完成上述实验，并验证新版对可能被旧版重置为 `null` 的 Lockfile 的 Legacy 行为；根据实际结果决定迁移说明及是否需要版本门禁，不预先新增 Lockfile 字段。

## 3.15 Clone 开发态

### 3.15.1 显式解锁

保留现有 `bender clone <pkg>` CLI、支持的 Source 类型、工作目录及 Bender.local 开发 Override 语义。Clone 是显式进入未锁定开发状态的操作，而不是接受新 Content Revision 的操作。按照原有 Clone 语义转为本地 Path 的目标 Package 及重新定位的 Path 子依赖，其 Lockfile 记录为 Path Source、`version: null`、`revision: null`。无需为此计算 Content Revision；不得为普通 Path 提供额外解锁入口。

仅允许改变原有 Clone 操作涉及的 Package，不改变无关依赖的 Source 或 Revision，不修改子 Package 自身 Lockfile。不新增 Development 字段、配置开关或独立状态类型；所有 Path `null` 统一表示 Unlocked。

### 3.15.2 使用和恢复锁定

- 普通依赖消费命令对 Unlocked 发出警告并允许，仍执行原有依赖访问所需的正常检查；不得把 Unlocked 报告为已校验一致。
- `verify --strict` 和 `revision --verify` 必须拒绝 Unlocked。
- 显式 Update 按 §4.3 授权范围重新计算并锁定，范围外 Unlocked 保留并警告。全量 Update 会锁定 Clone 开发依赖，之后内容修改触发 Mismatch。
- Snapshot 按 §3.8 重新关联 Git，并锁定其受影响 Path 子依赖；不自动解锁或接受无关变化。
- Clone 造成 Root Lockfile 字节变化时，Root Revision 按 §4.8 正常变化。

### 3.15.3 写入边界

Clone 必须复用统一原子 Lockfile Writer，遵守现有 Frozen/Locked 限制。完成原有目标准备、合法 Source 转换、受影响范围确定和必要前置检查后才可持久化 Bender.local 与 Lockfile 版本选择状态。前置检查失败时保留原 Lockfile 和持久化版本选择状态；不得将无效/不支持的 Revision 或其他错误当作解锁理由。跨文件事务回滚不是 v1 目标；缓存与临时 Checkout 副作用按 §3.10 处理。
