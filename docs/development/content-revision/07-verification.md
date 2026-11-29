# 7. 验证计划

基础目录含 **122** 项（原有 85 项 + ADD 37 项），另有 Q1–Q8 补充的 FLIST、CLONE、CMD、子用例及平台验证项；这不是当前自动测试函数总数。

P1 实际落地及本机结果见 [10-p1-validation](./10-p1-validation.md)。
Golden 向量实际保存在 `tests/content_revision/golden.json`，Python 参考实现为
`tests/content_revision/reference.py`。原 P1 `.f` 仅 Hash 原始字节用例属于历史验证。Q1 修订断言与 FLIST 覆盖已更新并执行。当前完整结果见 [集成验证记录](./11-integration-validation.md)。

## 7.1 测试分层与落点

| 层级 | 位置 | 工具 |
| :--- | :--- | :--- |
| 单元测试 | `src/content_revision/*` 的 `#[cfg(test)]` | 标准 `#[test]` |
| 集成测试 | `tests/content_revision.rs` + `tests/content_revision/fixtures/` | `assert_cmd`、`tempfile`、`pretty_assertions` |
| 黄金向量 | `tests/content_revision/golden/` | Rust 测试 + `reference.py` |
| Shell 回归 | `tests/*_test.sh`，由 `tests/run_all.sh` 收集 | bash |
| 性能 | `tests/content_revision/perf.sh`（手动/夜间） | `/usr/bin/time -v` 或 Rust bench |

约定：

- 每个 fixture 是最小 Bender Package，包含 `Bender.yml` 与可选 `Bender.lock`；
- 通过真实二进制运行（`assert_cmd`），不只测内部函数；
- 需要 Git 的用例在临时目录 `git init`，禁止依赖网络；
- 测试结束清理临时目录。

## 7.2 HASH：基础确定性

| ID | 操作 | 期望 |
| :--- | :--- | :--- |
| HASH-01 | 对相同 Package 连续计算两次 | Revision 相同 |
| HASH-02 | 修改 RTL 文件内容 | Revision 变化 |
| HASH-03 | 恢复 RTL 原始内容 | 恢复原始 Revision |
| HASH-04 | 修改文件名并同步 Manifest | Revision 变化 |
| HASH-05 | 修改 `Bender.yml` | Revision 变化 |
| HASH-06 | 修改 `Bender.yml` 注释 | Revision 变化 |
| HASH-07 | 修改 `Bender.lock` | Revision 变化 |
| HASH-08 | 创建原本不存在的 `Bender.lock` | Revision 变化 |
| HASH-09 | 删除已有 `Bender.lock` | Revision 变化 |
| HASH-10 | 修改未管理的 README | Revision 不变 |
| HASH-11 | 修改文件时间戳 | Revision 不变 |
| HASH-12 | 修改普通文件权限但仍可读 | Revision 不变 |
| HASH-13 | 移动整个 Package，保留内容 | Revision 不变（前提见 3.9.3） |
| HASH-14 | 复制 Package 到另一台机器 | 相同输入产生相同 Revision |
| HASH-15 | 对 Package 执行 `git init` | Revision 不变 |
| HASH-16 | 创建普通 Git Commit（受管理内容不变） | Revision 不变 |
| HASH-17 | Update/Snapshot/Clone 改变 Root Lockfile 原始字节 | Root Revision 变化 |
| HASH-18 | Update 写入前失败，Root 其他输入不变 | Root Revision 不变 |
| HASH-19 | 写入成功后 Checkout 失败 | Root Revision 反映新 Lockfile；若依赖未满足则 Verified Revision 失败 |
| HASH-20 | 无输入变化的重复 Update | Root Revision 不变 |

## 7.3 SRC：文件收集

| ID | 操作 | 期望 |
| :--- | :--- | :--- |
| SRC-01 | 修改普通 Source File | Revision 变化 |
| SRC-02 | 修改嵌套 Source Group 中的文件 | Revision 变化 |
| SRC-03 | 修改非激活 Target 的文件 | Revision 变化 |
| SRC-04 | 切换当前激活 Target | Revision 不变 |
| SRC-05 | 修改 Include Directory 中的头文件 | Revision 变化 |
| SRC-06 | 修改 Export Include Directory 中的头文件 | Revision 变化 |
| SRC-07 | 修改 Include Directory 子目录中的文件 | Revision 变化 |
| SRC-08 | 同一文件被多个 Source Group 引用 | 文件集合正确去重 |
| SRC-09 | 修改未声明且不在 Include Directory 的 RTL | Revision 不变 |
| SRC-10 | 删除已声明的 Source File | 计算失败 |
| SRC-11 | 删除已声明的 Include Directory | 计算失败 |
| SRC-12 | 文件路径逃逸 Package Root | 计算失败 |
| SRC-13 | 受管理文件为符号链接 | 计算失败 |
| SRC-14 | 文件不可读 | 计算失败 |
| SRC-15 | Include Directory 中存在内部管理目录 | 内部文件不被隐式收集 |
| SRC-16 | Include Directory 跨入已知依赖 Package | 隐式扫描排除；显式引用报错；不得重复 Hash |

### External Filelist（FLIST，Q1 修订）

| ID | 操作 | 期望 |
| :--- | :--- | :--- |
| FLIST-01 | 修改 Filelist 原始字节，解析集合不变 | Revision 变化 |
| FLIST-02 | 修改仅由 Filelist 引用的 RTL | Revision 变化 |
| FLIST-03 | 修改 Filelist 声明的 Include Directory 内头文件 | Revision 变化 |
| FLIST-04 | 修改 Filelist 中的 Define | Revision 变化 |
| FLIST-05 | Filelist 与普通 Source/Include 或另一 Filelist 重复引用 | 规范化路径去重 |
| FLIST-06 | 修改非激活 Target 的 Filelist 引用文件、切换 Target | 前者改变 Revision；后者不改变 |
| FLIST-07 | Filelist、已识别 Source 或 Include Directory 缺失/不可读，或 Parser 返回错误 | 计算失败，不退回仅 Hash Filelist |
| FLIST-08 | Filelist 本身或引用路径越界、显式绝对路径、symlink | 按既有规则拒绝 |
| FLIST-09 | Filelist 显式引用其他嵌套 Package 的文件或 Include Directory | 拒绝 |
| FLIST-10 | 对比 Bender 原有 Filelist 解析（含相对路径与环境变量） | 支持语法解释一致；普通 sources/script 行为不变；记录未知语法限制 |
| FLIST-11 | 无网络、无依赖 Checkout、父配置变化 | 独立计算成功，父配置不影响 Revision |
| FLIST-12 | 嵌套 Filelist | 若现有 Parser 支持，所有被消费 Filelist 及识别内容纳入 Hash；若不支持，记录限制并验证现有语义，不自行扩展 |

新增至少一个含 Filelist、间接 Source 与 Include File 的 Golden fixture；Rust/Python 对规范化输入集合及编码结果一致。现有不涉及 Filelist 的固定向量不应变化。Python 参考实现仍只负责既定文件集合的编码，不新增 Filelist Parser。

## 7.4 ENC：Canonical Encoding

| ID | 操作 | 期望 |
| :--- | :--- | :--- |
| ENC-01 | 打乱输入文件遍历顺序 | Revision 不变 |
| ENC-02 | 改变系统 Locale | Revision 不变 |
| ENC-03 | 使用不同线程数量计算 | Revision 不变 |
| ENC-04 | 文件名包含空格 | 正确计算 |
| ENC-05 | 文件名包含换行符 | 正确计算 |
| ENC-06 | 文件名包含 Unicode | 正确计算 |
| ENC-07 | 文件路径无法编码为 UTF-8 | 明确报错 |
| ENC-08 | 文件包含二进制数据 | 正确计算 |
| ENC-09 | 空 Lockfile 与缺失 Lockfile | Revision 不同 |
| ENC-10 | 修改换行符 LF/CRLF | Revision 变化 |
| ENC-11 | Hash 大小写与长度校验 | 仅接受 `sha256-v1:` 规范格式 |

### Golden Test Vector（必须有）

每个向量记录：

```text
Input Files（路径 + 原始内容或内容文件）
Normalized Paths
Individual SHA256 Digests
Canonical Encoded Bytes（hex）
Expected Content Revision（sha256-v1:...）
```

建议：`tests/content_revision/golden/<case>/` 存输入文件，`expected.json` 存路径、Digest、encoded hex、Revision。
至少覆盖：

- 单文件（只有 `Bender.yml`）；
- 多文件排序（`Bender.lock` 在 `Bender.yml` 前）；
- 文件名含空格/换行/Unicode；
- 空文件；
- 缺失 Lockfile 与空 Lockfile；
- 32 字节二进制 Digest 参与编码（不是 hex）；
- Domain 只含一个 NUL、Format Version = 1。

验收要求：Rust 与 Python 对同一文件集合产生完全一致的 Revision。
CI 无 `python3` 时可跳过，发布前必须人工执行一次。

## 7.5 LOCK：Lockfile 与命令行为

| ID | 操作 | 期望 |
| :--- | :--- | :--- |
| LOCK-01 | 首次 Update Path Dependency | 写入合法 Content Revision |
| LOCK-02 | 连续 Update 且内容未变 | Revision 不变 |
| LOCK-03 | 修改 Path Dependency 后 Checkout | Revision Mismatch |
| LOCK-04 | 修改 Path Dependency 后 Sources | 失败 |
| LOCK-05 | 修改 Path Dependency 后 Script | 失败且无正常脚本输出 |
| LOCK-06 | Mismatch 后执行 Update | 接受新 Revision |
| LOCK-07 | Update 后执行 Checkout | 成功 |
| LOCK-08 | 读取旧版 `revision: null` | 兼容并警告 |
| LOCK-09 | Strict Verify 检查 `revision: null` | 失败 |
| LOCK-10 | Lockfile 包含非法 Revision | 失败 |
| LOCK-11 | Lockfile 包含未知 Revision 协议 | 失败 |
| LOCK-12 | Update 期间某个文件无法读取 | 保留旧 Lockfile |
| LOCK-13 | Verify 时 Lockfile 缺失 | 失败且不生成 Lockfile |
| LOCK-14 | Revision 时 Lockfile 缺失 | 成功且不生成 Lockfile |
| LOCK-15 | Revision 时依赖尚未下载 | 成功 |
| LOCK-16 | Revision 时断开网络 | 成功 |
| LOCK-17 | Frozen 状态下依赖不匹配 | 失败且不更新 Lockfile |
| LOCK-18 | Path Dependency 本身包含 Git 仓库 | 使用 Content Revision |
| LOCK-19 | Local Override 将 Git 替换为 Path | 按 Effective Source 处理 |
| LOCK-20 | 选择性 Update | 按下列子用例验证授权范围 |
| LOCK-20a | 仅指定 Path 变化 | 成功，仅接受授权变化 |
| LOCK-20b | 范围外 Path Mismatch | 写入前失败，原 Lock 字节不变 |
| LOCK-20c | Recursive Update | 递归范围内允许更新 |
| LOCK-20d | Recursive Update 的共享依赖 | 授权范围内允许更新共享依赖 |
| LOCK-20e | `--new-only` 且已有 Path 内容变化 | 写入前失败 |
| LOCK-20f | 范围外 Unlocked `null`（Legacy/Clone） | 保留并警告 |
| LOCK-20g | 合法新增 Path Dependency | 计算并锁定 |
| LOCK-20h | `--no-checkout` 且范围外 Mismatch | 写入前失败 |
| LOCK-20i | 范围外 Source 未授权变化 | 写入前失败 |
| LOCK-21 | 写入前 Content Revision 检查失败 | 原 Lock 不变 |
| LOCK-22 | 原子替换失败 | 原 Lock 不变 |
| LOCK-23 | 写入成功后 Checkout 失败 | 返回非零，保留新 Lock |
| LOCK-24 | Snapshot 目标内容准备失败 | 原 Lock 与持久化版本选择状态不变 |

### Clone 开发态（CLONE，Q8）

| ID | 场景 | 期望 |
| :--- | :--- | :--- |
| CLONE-01 | Git 依赖 Clone | 原有 CLI/Override/Source 转换保留；目标 Path revision/version 为 null |
| CLONE-02 | Clone 重新定位 Path 子依赖 | 仅原有操作范围内显式解锁；无关 Source/Revision、子 Lock 不变 |
| CLONE-03 | Clone 后反复修改 RTL，执行普通消费 | 警告并允许；不隐式 Update，不把 Unlocked 报告为已验证 |
| CLONE-04 | Clone 后 Strict Verify / Verified Revision | 非零，无正常 Revision 输出，文件不变 |
| CLONE-05 | 授权 Update 后再修改 Clone 内容 | 重新锁定；之后 Mismatch 拒绝；范围外 Unlocked 保留 |
| CLONE-06 | Clone → Git commit → Snapshot | Git 锁定恢复；受影响 Path 子依赖按目标内容锁定 |
| CLONE-07 | Clone 前置检查失败或原子替换失败 | 前置失败保留原 Lock 和版本选择状态；替换失败保留旧 Lock；无跨资源回滚承诺 |
| CLONE-08 | Clone 遇到 Frozen/Locked 限制、非法 Revision 或其他错误 | 遵守限制；不得利用错误或无关范围隐式解锁 |

### 命令校验矩阵（CMD，Q8）

| ID | 场景 | 期望 |
| :--- | :--- | :--- |
| CMD-01 | checkout/sources/script/pickle/fusesoc 存在已锁定 Path Mismatch | 非零；无正常输出或新产物，已有输出文件不被提前截断 |
| CMD-02 | Mismatch 位于未激活 Target 的依赖 | 全图消费校验仍失败 |
| CMD-03 | path 指定多个 Package，其中一个 Mismatch | 非零，无任何正常路径输出 |
| CMD-04 | path 仅指定一致 Package，其他无关依赖 Mismatch | 不因无关依赖强制全图校验而失败 |
| CMD-05 | fusesoc --single，缺少 Lockfile 或依赖 | 保留 Root-only 行为，不新增隐式 Update/全图校验 |
| CMD-06 | packages/parents/config/audit/vendor 有无关 Mismatch | 不因新增强制内容校验而失败；保留原有其他错误语义 |
| CMD-07 | Audit 遇到 Git、Content Locked Path、Unlocked Path | 按 Source 分类；不把 Content Revision 当 Git Hash |
| CMD-08 | verify / revision --verify，存在 package_links 或缺失 Checkout/Lock | 不下载、不 Checkout、不生成 Lock、不修改链接；按既有验证语义失败或成功 |
| CMD-09 | Update/Snapshot/Clone 遇到旧 Revision Mismatch | 专用授权策略生效，不被普通消费校验误拦截；范围约束保持 |
| CMD-10 | 外部插件、clean/init/completion | 保留原有分发与操作语义；不新增隐式内容验证保证 |

## 7.6 DEP：多级依赖

依赖图：`A -> B -> C`、`A -> D -> C`。B、C、D 可分别使用 Git 或 Path。

| ID | 操作 | 期望 |
| :--- | :--- | :--- |
| DEP-01 | A Update | 所有 Path Dependency 被锁定 |
| DEP-02 | 修改 C 的源代码 | C Revision 变化 |
| DEP-03 | C 修改但 B 自身内容未变 | B Revision 不变 |
| DEP-04 | C 修改后仅更新 A | A 可以接受 C 的新 Revision |
| DEP-05 | 仅更新 A | B 自身 Lockfile 不被修改 |
| DEP-06 | 修改 B 自身 Lockfile | B Revision 变化 |
| DEP-07 | 修改 A 的 Lockfile | B Revision 不变 |
| DEP-08 | B 的 Lockfile 与 A 的全局解析不同 | 只按 A 的 Lockfile 校验 |
| DEP-09 | 共享依赖 C 被多次引用 | 正确去重或复用 Hash 结果 |
| DEP-10 | A 与 B 形成循环依赖 | 拒绝解析或更新 |
| DEP-11 | 子 Package 不存在 Lockfile | 可以正常计算 Revision |
| DEP-12 | 父 Lockfile 被隐式纳入子 Package | 计算拒绝，不产生自引用 |

## 7.7 GIT：既有功能回归

| ID | 内容 |
| :--- | :--- |
| GIT-01 | Git Revision 解析 |
| GIT-02 | SemVer 版本解析 |
| GIT-03 | Git Checkout |
| GIT-04 | Git Dependency Update |
| GIT-05 | Git 与 Path 混合依赖 |
| GIT-06 | `Bender.local` Override |
| GIT-07 | 现有 Source Group 与 Target 过滤 |
| GIT-08 | 现有工具链 Script 生成 |
| GIT-09 | 自定义 Checkout Directory |
| GIT-10 | Frozen / Locked 工作流 |

Bender 现有测试集合必须继续通过。

## 7.8 ADD：v1.1 新增测试

### 7.8.1 独立性（ADD-01..05）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-01 | 无 Git 环境计算 Revision | 成功 |
| ADD-02 | 无网络环境计算 Revision | 成功 |
| ADD-03 | 缺失依赖 Checkout | 独立 Revision 查询成功 |
| ADD-04 | 父 Package 的 `Bender.local` 变化 | 子 Package Revision 不变 |
| ADD-05 | 相同 Package 在不同 Resolver Context 中使用 | Revision 相同 |

### 7.8.2 策略（ADD-06..11）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-06 | 新 Path Dependency 默认 Update | 自动锁定 |
| ADD-07 | Legacy null Revision | 普通模式警告 |
| ADD-08 | Strict Verify 检查 null Revision | 失败 |
| ADD-09 | Hash 计算失败 | 不降级为 null |
| ADD-10 | Revision Mismatch | 不触发自动 Update |
| ADD-11 | 纯 Git 工程普通构建 | 不触发 Content Revision 扫描 |

### 7.8.3 Override（ADD-12..15）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-12 | Git Locked Source 被临时 Path Override | 不直接比较两种 Revision |
| ADD-13 | Strict Verify 检查未锁定 Override | 失败 |
| ADD-14 | 显式持久化 Path Override | Source 与 Revision 类型匹配 |
| ADD-15 | Path Dependency 中执行 `git init` | Revision 不变 |

### 7.8.4 Package Ownership（ADD-16..20）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-16 | Include Directory 覆盖嵌套 Package | 不隐式收集子 Package |
| ADD-17 | 修改被排除的嵌套 Package RTL | 父 Package 自身 Revision 不变 |
| ADD-18 | 显式跨 Package 文件引用 | 返回明确错误 |
| ADD-19 | 修改 Package-owned Header | Revision 变化 |
| ADD-20 | 声明的 Generated RTL 尚未生成 | 计算失败 |

### 7.8.5 协议与确定性（ADD-21..26）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-21 | 解析 `sha256-v1:` Revision | 成功 |
| ADD-22 | 解析不支持的协议版本 | 失败 |
| ADD-23 | 相同输入重复生成 Lockfile | 内容一致 |
| ADD-24 | Lockfile 内容无变化 | 不修改时间戳 |
| ADD-25 | 移动 Package 且保持所有输入字节一致 | Revision 不变 |
| ADD-26 | 修改 Lockfile 内部路径字节 | Revision 变化 |

### 7.8.6 Verified Revision（ADD-27..32）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-27 | 普通 Revision 与 Verified Revision | 成功时结果一致 |
| ADD-28 | 存在未锁定 Path Dependency | Verified Revision 失败 |
| ADD-29 | 依赖内容变化 | Verified Revision 失败 |
| ADD-30 | 缺失 Git Checkout | Verified Revision 失败 |
| ADD-31 | Verified Revision 失败 | 不输出正常 Revision |
| ADD-32 | Verified Revision 执行前后 | Package 内容不变 |

### 7.8.7 Snapshot 与性能（ADD-33..37）

| ID | 测试内容 | 期望结果 |
| :--- | :--- | :--- |
| ADD-33 | Snapshot | 按下列子用例验证原有工作流及 Path 子依赖维护 |
| ADD-33a | 普通 Path 内容变化后 Snapshot | 不自动接受变化 |
| ADD-33b | 原 Git Snapshot 工作流 | 行为保持不变 |
| ADD-33c | 重新定位 Path 子依赖 | 记录目标内容 Revision，不写 null |
| ADD-33d | 本地开发内容不同于目标 Git 内容 | 使用目标内容计算 |
| ADD-33e | 目标 Path 内容无法获取 | 写入前失败 |
| ADD-33f | 无关 Path Dependency | 保留锁定 Revision，不隐式接受变化 |
| ADD-33g | Snapshot 成功 | 不修改子 Package Lockfile；仅允许原有语义要求的 Source 变更 |
| ADD-34 | 同一个 Package 被多次访问 | 稳定输入下只需一次 Hash |
| ADD-35 | 不同线程调度顺序 | Revision 一致 |
| ADD-36 | 纯 Git 工程性能测试 | 无新增的全量源文件扫描 |
| ADD-37 | 大规模 Generated RTL | 流式读取、内存占用受控 |

## 7.9 性能与内存

| 规模 | 文件数 | 总大小 |
| :--- | :--- | :--- |
| Small | 100 | 1 MB |
| Medium | 1,000 | 50 MB |
| Large | 10,000 | 500 MB |
| Stress | 50,000 | 2 GB |

记录：

- Content Revision 计算时间；
- 文件读取吞吐量；
- 峰值内存；
- Update / Checkout / Sources / Script 相比基线增加的时间；
- 冷/热文件缓存对比；
- 单次 `bender script` 实际执行的 Package Hash 次数；
- 共享依赖去重效果；
- 纯 Git 工程性能回归；
- `bender revision` 与 `bender revision --verify` 的耗时差异；
- Include Directory 扫描耗时；
- 大型 Generated RTL Package 的读取吞吐量。

不规定绝对毫秒指标，但不得为一次 Revision 查询重复解析完整依赖图或重复 Hash 同一稳定 Package。
纯 Git 工程的普通工作流不得因新功能扫描全部 Git Package 源文件。

### 平台、工具链与发布验证（Q6/Q7/Q9/Q10/Q11）

| ID | 场景 | 期望/阶段 |
| :--- | :--- | :--- |
| PLATFORM-01 | Windows/macOS 大小写冲突、Unicode 路径、普通文件路径 | 保守冲突拒绝，原始大小写编码；P1/P4 CI |
| PLATFORM-02 | Windows 已有 Lockfile 原子替换及注入失败 | 成功替换或保留旧文件；P2 |
| COMPAT-01 | 上一版 Bender 读取新 Lock、Checkout、Update、新版再读取 | 记录实际行为及迁移说明；发布前，必要时评估门禁 |
| CLI-PLUGIN-01 | 同名插件与未知命令 | 内置优先、未知命令原分发不变；发布说明 |
| MSRV-01 | `cargo +1.89.0 test --locked --workspace` | 锁定依赖树通过；失败定位 crate；P1/P4 CI |

## 7.10 验收门禁

```sh
cargo fmt --check
cargo clippy
cargo test --workspace
NO_COLOR=1 BENDER="$PWD/target/debug/bender" tests/run_all.sh
```

发布前额外执行：

- Golden Vector（Rust + Python）一致；
- LOCK-05 确认 stdout 无部分脚本；
- LOCK-12 确认旧 Lockfile 未被破坏；
- ADD-27/31 确认 Verified Revision 输出语义；
- ADD-34 确认单命令内 Hash 次数；
- 性能数据归档到 PR 描述或文档。
