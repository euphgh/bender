# 4. 命令行与校验策略

## 4.1 命令行为总览

| 命令 | Content Revision 行为 | 允许更新锁定值 |
| :--- | :--- | :--- |
| `bender update` | 计算并记录 Revision | 是 |
| `bender checkout` | 校验 Revision | 否 |
| `bender sources` | 校验后输出源文件 | 否 |
| `bender script` | 校验后生成脚本 | 否 |
| `bender path` | 校验全部指定依赖 | 否 |
| `bender pickle` | 校验完整依赖图后生成产物 | 否 |
| `bender fusesoc` | 校验完整依赖图后写入 .core | 否 |
| `bender fusesoc --single` | Root-only，无依赖内容校验 | 否 |
| `bender clone` | 原有操作范围内显式解锁为 Path | 仅原有操作范围内 |
| `bender snapshot` | 保留 Git Snapshot 语义，维护受影响 Path 子依赖 Revision | 仅原有操作范围内 |
| `bender revision` | 查询 Root Package 的 Revision | 否 |
| `bender revision --verify` | 严格校验 + 查询 | 否 |
| `bender verify [--strict]` | 验证依赖锁定状态 | 否 |

`revision` 与 `verify` 为内置命令，内置命令优先于同名外部插件；未知命令继续使用现有 `external_subcommand` 插件分发机制。不得为此新增兼容别名或修改插件查找协议。发布说明必须提示同名插件遮蔽及迁移影响（Q10）。

## 4.2 校验策略

命令层根据 Verification Status 决定行为，不得把策略写进 Engine。

| 状态 | 普通依赖访问 | Strict Verify | 显式 Update |
| :--- | :--- | :--- | :--- |
| Match | 允许 | 允许 | 允许 |
| Mismatch | 拒绝 | 拒绝 | 范围内接受新值；范围外拒绝 |
| Unlocked（`null`） | 警告并允许 | 拒绝 | 范围内计算并写入；范围外保留并警告 |
| SourceMismatch | 警告并允许（保留现有行为） | 拒绝 | 仅在显式持久化时接受 |
| Calculation Error | 拒绝 | 拒绝 | 拒绝写入 |
| Invalid / Unsupported Revision | 拒绝 | 拒绝 | 拒绝，不得静默覆盖 |

Update 接受新内容时可以直接 Calculate，不必先 Verify。Unlocked 统一涵盖旧 Lockfile 和 Clone 开发态；Clone 是唯一允许主动写入 Unlocked 的开发操作，适用 §3.15 专用策略，不属于计算失败降级。普通消费命令对已锁定 Path 执行完整性校验，不等同于 Strict Verify 的额外 Git/Source/Unlocked 要求。

Content Locking / Verification 遇到文件不存在、不可读、路径非法、Hash 失败、Revision 格式不支持时，
**不允许降级为 `revision: null`**。未锁定与计算失败必须严格区分。

## 4.3 `bender update`

### 4.3.1 基本行为

处理最终依赖图中的全部 Path Dependency（含直接与传递依赖），但处理不等于接受全部新 Revision。按 Effective Source 计算，并检查 Locked Source 与 Revision 类型一致。不得修改子 Package Lockfile，不得为计算 Revision 执行子 Package Update，不改变 Git 版本解析策略；`frozen: true` 时拒绝更新。

### 4.3.2 更新范围

复用现有 `keep_locked` 机制确定更新权限，不另建 Path 更新范围。

| Update 模式 | 已有 Path Dependency | 新增 Path Dependency |
| :--- | :--- | :--- |
| 全量 Update | 全部计算并接受 | 计算并锁定 |
| 选择性 Update | 范围内接受，范围外保持锁定并校验 | 计算并锁定 |
| `--recursive` | 递归范围内接受，范围外保持锁定并校验 | 计算并锁定 |
| `--new-only` | 保持已有 Revision 并校验 | 计算并锁定 |

更新权限以 Package 为单位而非依赖边为单位。共享依赖在授权范围内时可以更新，即使其他未更新的 Package 也依赖它；仍须满足 Resolver 的约束。

### 4.3.3 范围外依赖校验

对于 `keep_locked` 中仍存在于最终依赖图的 Path Dependency：

| 已有状态 | 行为 |
| :--- | :--- |
| Content Revision Match | 保留原值 |
| Content Revision Mismatch | 写入前拒绝整个 Update |
| Unlocked `null` | 保留并警告 |
| Invalid / Unsupported | 拒绝 |
| Calculation Error | 拒绝 |

不得静默接受范围外 Source 变化，不得用 `null` 代替计算失败。诊断应列出检测到的范围外 Mismatch，并提示扩大显式更新范围或全量 Update。Invalid/Unsupported Revision 不得静默覆盖。

### 4.3.4 执行流程

1. 读取现有 Lockfile 与 Root Manifest，按现有参数构造 `keep_locked`。
2. 解析候选依赖图，确认 Locked/Effective Source；准备计算所需的目标内容。
3. 对授权范围内和合法新增 Path 计算并接受 Revision。
4. 对范围外已锁定 Path 重新计算并校验，保留已有 Revision；对 Unlocked `null` 保留并警告。
5. 全部必要检查通过后，构造并原子写入 Root Lockfile；原始字节无变化则跳过写入。
6. 按原有行为执行后续 Checkout。

`--no-checkout` 仅关闭写入后的 Checkout，不得绕过写入前计算和范围校验。

### 4.3.5 写入与 Checkout 边界

所有必要的解析、目标内容准备和 Content Revision 检查均须在写入前成功；失败时保留旧 Lockfile。原子替换成功后，后续 Checkout 失败返回非零，但保留新 Lockfile，不自动回滚 Checkout 或缓存。完整事务回滚不属于本功能。详见 [03-lockfile](./03-lockfile.md) §3.10。

## 4.4 `bender checkout`

Git Dependency 保留现有行为。Path Dependency：

```text
actual = calculate_content_revision(package)
if actual != expected:
    return RevisionMismatch
```

不得：

- 修改 Path Dependency 文件内容；
- 自动执行 Git Checkout；
- 自动接受新 Revision；
- 自动修改 `Bender.lock`；
- 自动更新子 Package 的 Lockfile。

失败返回非零退出码。

## 4.5 `bender sources` 与 `bender script`

这两个命令直接产出综合/仿真输入，必须在输出前完成需要校验的 Path Dependency 校验。

```sh
bender script vivado -t synthesis > compile.tcl
```

Mismatch 时：

- 返回非零；
- stderr 包含原因；
- 不得向 stdout 写入看似有效的部分脚本。

当前 `sources` 与 `script` 都是先构造结果再写 stdout，把校验放在命令分发之前即可满足要求。

## 4.6 `bender path`

`bender path <pkg...>` 必须对全部指定 Package 应用普通校验策略（包括已锁定 Path 的实际内容比较），所有检查通过后才打印任何路径；不要求校验无关 Package。
失败时不得输出可被调用者误认为有效目录的结果。当前实现是在 checkout 后一次性打印，校验放在打印前。

## 4.7 `bender snapshot`

保留现有 CLI 及 Git Snapshot 工作流，不新增普通 Path Dependency 更新入口；普通 Path 通过 Update 接受新 Revision。对于 Snapshot 创建或重新定位的 Path 子依赖，必须计算目标内容的 Revision 并在写入前完成必要检查。不得隐式接受无关 Path 变化，不修改子 Package Lockfile。允许原有语义要求的 Source 转换和重新定位。详见 [03-lockfile](./03-lockfile.md) §3.8。

## 4.8 `bender revision`

功能：计算 Root Package **自身**的 Content Revision。默认不解析、不校验依赖。

```sh
bender revision
# stdout: sha256-v1:<64 hex>
```

| 属性 | 要求 |
| :--- | :--- |
| Git 仓库 | 不要求存在 |
| `Bender.lock` | 不要求存在 |
| 依赖下载 | 不要求完成 |
| 网络访问 | 不允许 |
| 依赖解析 | 不允许 |
| 文件修改 | 不允许 |
| Target 参数 | 不影响 Revision |
| 标准输出 | 单行 Revision |
| 错误输出 | stderr |
| 成功/失败退出码 | 0 / 非零 |

即使 Root Package 在 Git 仓库中，也输出 Content Revision，而不是 Git Commit。

**重要语义**：Root Revision 同时标识自身受管理内容与自身 Lockfile 的原始字节。
- 依赖实际内容变化但 Root Lockfile 未更新时，若 Root 自身其他输入不变，Revision 保持不变；依赖校验可能失败。
- Update/Snapshot/Clone 改变 Lockfile 原始字节（包括合法 Source 路径重新定位）时，Root Revision 随之变化。
- 写入前失败且 Root 其他输入不变时，Revision 不变；写入成功后 Checkout 失败不回滚，Revision 仍反映新 Lockfile。
- 相同输入的重复 Update 不得改变 Revision。

`revision --verify` 额外确认实际依赖满足锁定状态，不改变计算协议。

### 4.8.1 `bender revision --verify`

等价于在同一次命令执行中完成：

```sh
bender verify --strict && bender revision
```

要求：

- Verification 失败时返回非零；
- 不输出正常 Revision 字符串；
- 不修改任何文件；
- 不执行 Update、不自动下载依赖；
- 成功时 stdout 仅包含 Root Content Revision；
- 复用 Manifest、Lockfile 和依赖检查结果；
- 两个命令都成功时，`revision` 与 `revision --verify` 输出必须完全相同；
- `--verify` 只增加验证前置条件，不改变 Revision 算法。

适合 CMake、CI、RTL 编译器和仿真加速工具：

```sh
RTL_REVISION=$(bender revision --verify)
```

Verified Revision 仍不是完整 Build Hash；Target、Defines、Parameters、工具版本和 Bender 之外的外部输入
仍需构建系统记录。

### 4.8.2 `bender revision --files`（SHOULD）

输出当前参与 Revision 计算的文件集合，使用与 Hash 协议相同的规范化路径和排序：

```text
Bender.lock
Bender.yml
include/defs.svh
rtl/arbiter.sv
rtl/router.sv
```

用于确认内容边界、排查 Revision 意外变化、检查 Include Directory 与嵌套 Package 排除规则。
不作为核心功能前置依赖。

### 4.8.3 `bender revision --json`（MAY）

未来可选输出：

```json
{
  "package": "router",
  "revision": "sha256-v1:...",
  "algorithm": "sha256",
  "protocol_version": 1,
  "file_count": 5,
  "lockfile_present": true
}
```

v1 不要求实现 SBOM/SPDX/CycloneDX 或完整 Build Provenance。

## 4.9 `bender verify`

验证 Root Package 的依赖是否与 Lockfile 一致，不修改任何内容。

基本要求：

- 必须存在 `Bender.lock`（缺失报错，且不生成）；
- 不自动 Update / Checkout；
- 校验所有带 Content Revision 的 Path Dependency；
- Git Dependency 检查实际 Checkout 与锁定 Revision 是否一致；
- 缺失 Checkout 报错，不自动下载；
- 不递归验证子 Package 自己的 Lockfile。

严格模式 `bender verify --strict` 额外要求：

- 全部有效 Path Dependency 已锁定（拒绝 `null`）；
- Path Revision 一致；
- Git Checkout 与锁定 Revision 一致；
- Git Dependency 不存在影响受管理内容的未提交修改；
- 当前 Effective Source 与锁定状态一致；
- 不存在缺失依赖。

推荐发布门禁：

```sh
bender verify --strict && bender revision
```

## 4.10 隐式 Update 与 Frozen

现有 Bender 在 Lockfile 不存在时会隐式 update。兼容策略：

- Lockfile 不存在：允许按原机制首次生成，且必须为 Path Dependency 记录 Content Revision；
- Lockfile 已存在且 Mismatch：不得把它当作自动 Update 的触发条件；
- 遵守 Frozen / Locked 限制；
- `revision`、`revision --verify`、`verify` 不允许隐式 Update。

> 当前 `cli.rs` 对除 `update`/`clean`/`fusesoc --single` 以及更早返回的 `init`/`completion` 外的命令，
> 在 Lockfile 缺失时都会调用 `update::run_plain`。`verify` 必须在进入该逻辑前拦截；
> `revision` 更早退出。

## 4.11 哪些命令执行校验

### 4.11.1 命令职责与范围（Q8）

命令层决定 Verification Scope 和 Policy；不得在 Engine 或共享底层访问函数中无条件应用普通消费校验。下表为正式命令矩阵。消费类普通校验针对已锁定 Path；显式 Verify 另按 §4.9 检查 Git Checkout 等状态。

| 命令 | 校验范围与策略 |
| :--- | :--- |
| `revision` / `revision --files` | Root 自身计算，无依赖校验；不解析/更新依赖 |
| `revision --verify` / `verify --strict` | 全部依赖，严格模式，只读 |
| `verify` | 全部依赖，普通显式验证，只读 |
| `checkout` / `sources` / `script` / `pickle` / `fusesoc` | 完整依赖图，普通消费校验，不按 Target 裁剪 |
| `path <pkg...>` | 全部指定 Package，普通消费校验 |
| `fusesoc --single` | Root-only，无依赖内容校验，不要求完整 Lockfile |
| `packages` / `parents` / `config` / `audit` | 元数据查询，无强制内容校验 |
| `update` | §4.3 专用授权更新和范围外校验 |
| `snapshot` | §4.7 / §3.8 专用检查 |
| `clone` | §3.15 专用开发态解锁 |
| `vendor` | 无普通依赖强制校验；Vendor Upstream 独立锁定非目标 |
| `clean` / `init` / `completion` | 不执行依赖内容校验 |
| 外部插件 | 不提供隐式校验保证；插件或调用者显式 Verify |

`pickle` 必须在实际读取/重写源代码和创建输出文件前完成校验；普通 `fusesoc` 必须在生成任何 .core 文件前完成校验；`sources`、`script`、`path` 必须在正常 stdout 输出前完成全部所需检查。保留原有依赖准备行为，但不得将 Mismatch 当作自动接受或 Update 的触发条件。

`audit` 不将内容 Mismatch 作为失败条件；必须按 Source 类型识别 Path，不得以 `revision.is_some()` 或 `revision.is_none()` 推断 Git/Path。Path Content Revision 可显示为 Path (content-locked)，不当作 Git Hash；Unlocked 不显示为已锁定。

`vendor` 保留其独立 upstream/copy/patch 工作流；产生的文件若通过 Root 受管理声明纳入，仍自然参与 Root Revision。

### 4.11.2 共享前置流程与只读边界

统一校验服务由命令语义驱动，Scope 为全图、指定 Package 或无强制校验；Mode 为 Normal/Strict。Update/Snapshot/Clone 使用各自专用策略，不能被普通消费校验误拦截。单次命令内复用稳定 Package 的计算结果，避免重复 Hash。

`cli.rs` 在命令分发前可能维护 `workspace.package_links`、准备 Checkout、创建目录和链接。消费类命令应在依赖内容实际交付或产物写入前校验；若 package_links 是其有效依赖访问入口，也须覆盖对应使用的依赖，不得借公共前置流程绕过校验。元数据命令保留原有初始化行为，不承诺完全无副作用。

`verify` 和 `revision --verify` 必须在隐式 Update、Checkout、下载和 package_links 修改之前进入专用只读路径；Plain Revision 更早退出。不得仅在最终命令分发处加校验而遗漏这些副作用。具体接入见 [05-implementation](./05-implementation.md)。

### 4.11.3 Clone 开发工作流

`bender clone <pkg>` 保留现有 CLI；按 §3.15 将原有操作范围中的目标及重新定位的 Path 子依赖置为 Unlocked。普通消费警告并允许继续迭代；严格验证拒绝，直至授权 Update 或 Snapshot 恢复相应锁定。不得修改无关依赖或新增 Development 配置。

## 4.12 诊断

### 4.12.1 Mismatch

```text
Error [CONTENT_REVISION_MISMATCH]:
  Path dependency content does not match the lockfile.

  Package:   router
  Path:      ip/router
  Expected:  sha256-v1:8f21c9...
  Actual:    sha256-v1:6a38e2...
  Lockfile:  /project/SoC/Bender.lock

To accept the current dependency content,
run 'bender update'.
```

必须包含：Package 名、实际路径、Expected、Actual、用于校验的 Root Lockfile、修复建议。
Frozen 模式下提示先按现有 Frozen 工作流解除/更新锁定。

### 4.12.2 Unlocked / Source 不一致

```text
# Unlocked，普通模式
Warning: path dependency 'router' has no locked content revision.
Run 'bender update' to lock its current content.

# Unlocked，严格模式
Error: path dependency 'router' is not content-locked.

# SourceMismatch，普通模式
Warning: dependency 'router' is locked as Git but currently resolves to a Path source.
Strict verification will reject this state.
```

### 4.12.3 错误分类

| 错误类型 | 触发条件 |
| :--- | :--- |
| `ManifestNotFound` | Package 缺少有效 Manifest |
| `ManifestParseError` | Manifest 无法解析 |
| `SourceFileNotFound` | 已声明源文件不存在 |
| `IncludeDirNotFound` | 已声明 Include Directory 不存在 |
| `SourceReadError` | 文件不可读 |
| `PathOutsidePackage` | 文件位于 Package 边界之外 |
| `InvalidPathEncoding` | 路径无法按协议编码 |
| `UnsupportedFileType` | 文件类型不受支持 |
| `SymlinkNotSupported` | 受管理路径包含符号链接 |
| `OverlappingPackageContent` | 输入违反 Package 内容归属边界 |
| `InvalidRevisionFormat` | Revision 格式非法 |
| `UnsupportedRevisionFormat` | Revision 协议不受支持 |
| `RevisionMismatch` | Expected 与 Actual 不一致 |
| `UnlockedPathDependency` | 严格模式下依赖未锁定 |
| `DependencyCycle` | 依赖图存在循环 |
| `ConcurrentModification` | Hash 期间文件被修改 |
| `LockfileWriteError` | 无法安全写入 Lockfile |

任何无法完整计算 Revision 的情况都必须返回错误；不得跳过不可读文件，
不得用空 Hash 或 `unknown` 代替有效 Revision。

当前诊断体系在 `src/diagnostic.rs`：`Warnings` 已有 `W01`–`W18`。
建议新增 Unlocked 警告（如 `W19`），并为 Content Revision 错误使用稳定的 `miette` code。
