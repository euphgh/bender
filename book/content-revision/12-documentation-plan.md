# 12. 用户手册整合与开发文档整理计划

状态：已确认，待实施。本文是文档重构任务书，不是新的功能规范，也不改变已有实现或发布门禁。

基线：`c063ac6e`（已包含 Content Revision 的初步用户说明）。P1–P3 已实现，P4 Linux/MSRV/兼容/性能验证已完成；Windows/macOS CI、正式协议冻结及发布仍待确认。实际证据见 [11-integration-validation](./11-integration-validation.md)。

## 12.1 目标与范围

将 Content Revision 作为 Bender 原有 Package、Dependency、Lockfile 和 Workflow 概念的组成部分，融入英文 mdBook 用户手册 `book/src/`。用户应能仅通过用户手册理解、使用和排查本功能，不需要阅读内部设计历史。

- 用户手册：解释外部行为、概念、命令、实际示例、错误恢复、迁移与限制；沿用现有英文风格和导航层次。
- 开发文档：保留规范、Canonical Encoding、架构、内部 API、Q1–Q12 决策、测试计划、历史及实际验证数据；不整篇复制到用户手册。
- 本任务只修改文档及必要的文档路径引用；不修改 Rust 行为、Hash Protocol、CLI、测试预期或发布状态。若源码与规范不一致，记录问题并提交评审，不通过文档自行改变设计。
- 不宣称本功能已进入上游 Bender 的正式发行版，不以 Linux 验证代替跨平台门禁。

阅读依据：[01-requirements](./01-requirements.md)、[02-specification](./02-specification.md)、[03-lockfile](./03-lockfile.md)、[04-cli](./04-cli.md)、[11-integration-validation](./11-integration-validation.md)。同时核对当前实现、CLI --help 和测试；旧设计记录不得覆盖最新已实现决策。

## 12.2 目标目录与导航

保留现有 mdBook 结构，新增两个英文页面：

```text
book/
  book.toml
  src/
    SUMMARY.md
    content_revision.md
    workflow/
      content_locking.md
    ... existing chapters
docs/
  development/
    content-revision/
      README.md
      01-requirements.md ... 12-documentation-plan.md
      validation/
```

在 Concepts 下 Lockfile 之后增加 Content Revision；在 Workflows 下 Dependencies 之后增加 Content Locking。同步更新 `concepts.md`、`workflows.md` 的入口。保留其他章节名称、顺序及既有可用链接。开发文档迁移放在 D3 独立提交中，D1/D2 期间原路径保持可读。

## 12.3 D1 — Concepts

### 新增 `book/src/content_revision.md`

建议章节：

1. What is a Content Revision?
2. Git Revisions and Content Revisions
3. What Content is Included?
4. Package Identity and Dependency Locking
5. Unlocked Dependencies
6. Verification
7. Portability and Limitations

必须说明：

- Content Revision 标识 Package 自身受 Bender 管理的内容；不依赖 Git，不等于 Git HEAD。Git Dependency 仍以 Git Revision 锁定；Path 即使在 Git 工作树内也使用 Content Revision。
- `sha256-v1:<64 lowercase hex>`，不需要在用户章节解释二进制协议布局。
- 输入包括自身 Manifest 原始字节、全部 Target 下的直接/间接源文件、Include Directory 的保守文件收集、Filelist 原始字节及现有 Parser 识别的包内 Source/Include、自身可选 Lockfile 原始字节。
- 解释 Package 所有权、嵌套 Package、路径边界、绝对路径及 symlink 限制、缺失生成 RTL 需先生成、未知 Filelist 语法的覆盖限制；不宣称完整 HDL 预处理或完整构建输入分析。
- Identity（revision）、Locking（update）、Verification（verify）分离；Root 的依赖实际内容改变而自身 Lockfile 不变时，普通 Root Revision 可能不变，但校验可失败。
- Content Revision 可检测 Path 内容变化，不能下载或恢复历史 Path 内容；相同身份不是完整 Build Hash，不涵盖所有工具版本、参数、外部输入或并发原子快照。

### 修改既有概念文档

| 文件 | 具体要求 |
| :--- | :--- |
| SUMMARY.md | 增加 Concept 导航；D2 增加 Workflow 导航 |
| index.md | 增加 Path 内容锁定/校验特性，避免承诺所有环境完全相同 |
| principles.md | 将 reproducibility 从仅 Git 扩展至 Git 与 Path，区分恢复和校验 |
| concepts.md | 添加概念入口 |
| bender_files.md | Lockfile 记录 Git/Path Revision；说明 Update/Snapshot/Clone 写入，Local 与 Lock 的区别 |
| dependencies.md | 整合 Path Content Revision、授权更新、无历史恢复及临时 Override，链接概念/工作流 |
| lockfile.md | 按 Source 解释 revision/version；Locked/Unlocked、旧格式、原子提交及兼容迁移；示例用有效格式且标记示意值 |
| local.md | 区分手工临时 Override、Clone 持久化开发态及 Snapshot 恢复 Git |
| sources.md | 在 Filelist/Include 章节补充内容覆盖、相对 Filelist 目录、所有 Target 和边界规则 |
| getting_started.md | 可选介绍 revision/verify，保留原有入门主线 |

D1 退出：新增概念页可导航；上述页面术语一致，无仅 Git 锁定或 Path 历史恢复的误导描述。现有功能介绍保持可用。

## 12.4 D2 — Workflows and Commands

### 新增 `book/src/workflow/content_locking.md`

建议章节：

1. Declaring a Path Dependency
2. Locking Local Contents
3. Detecting Content Changes
4. Accepting Changes
5. Verifying Dependencies
6. Recording Build Provenance
7. Migrating Existing Projects

提供可执行的最小 Root + router Package 示例（两份有效 Manifest 和实际 HDL 文件，必要时说明目录布局），使用以下流程：

```sh
bender update
bender revision
# Edit a managed file in ip/router, then observe a mismatch:
bender script verilator
# Accept the intended change:
bender update router
bender checkout
bender verify --strict
bender revision --verify
```

明确预期失败是演示步骤，而非正常命令序列中的成功步骤；不要伪造实际 Hash。说明 `--files` 调试输入、选择性更新范围外 Mismatch、`--recursive`、`--new-only` 与 `--no-checkout` 的边界。迁移旧 null 依赖时显式 update，不能依赖读取时自动迁移。

产物追踪示例：

```sh
RTL_REVISION=$(bender revision --verify) || exit 1
printf '%s\n' "$RTL_REVISION" > rtl-revision.txt
```

仅将其称为已验证的 Package 身份；构建系统还应记录 Target、Defines、Parameters、工具版本及其他输入。输出重定向可能由 shell 提前截断文件，不能将 Bender 不输出正常结果误写为 shell 保留旧文件；需要保留旧产物时使用临时文件并在成功后替换。

### 修改既有工作流及命令

| 文件 | 具体要求 |
| :--- | :--- |
| workflows.md | 增加 Content Locking 入口 |
| workflow/dependencies.md | 新增/全量/选择性/递归/new-only 更新；范围外 Mismatch；Path checkout 校验而非历史恢复；Audit 按 Source 分类 |
| workflow/package_dev.md | Clone 目标及受影响子依赖显式 null，普通消费警告、严格拒绝；授权 Update 重锁；Snapshot 需目标 Git 内容可用且受管理文件一致，正确解释现有 flags；发布前推送可获取的 Commit |
| workflow/ci.md | 使用支持本功能的 fork 二进制、固定版本/commit 或明确构建方式；禁止旧版 0.31.0 示例被误用为 Content Revision 门禁；先检查 Lockfile 存在，再 checkout、strict verify/verified revision；正常 CI 不 update，Path 内容需自行提供；缓存不能代替验证 |
| workflow/scripts.md | 说明消费前校验完整依赖图（不按 Target/输出过滤裁剪）；失败退出和安全产物处理 |
| commands.md | 将末尾 Content-locking workflows 拆入对应命令章节，避免重复；保留命令参数与其他既有内容；链接 Concept/Workflow |

命令参考必须准确区分：

| 命令 | 外部行为 |
| :--- | :--- |
| revision / --files | 独立 Root 计算，不解析/下载/验证依赖，无文件修改 |
| verify / verify --strict / revision --verify | 显式只读全图验证，不隐式 update、checkout、下载或维护 package_links；Strict 拒绝 Unlocked、SourceMismatch、Git 受管理内容的未提交变化；Verified Revision 失败无正常 digest，成功与普通 revision 相同 |
| checkout / sources / script / pickle / fusesoc | 普通全图消费校验；已锁定 Path Mismatch 拒绝，Unlocked 和临时 SourceMismatch 警告；输出或直接产物写入前完成检查 |
| path <pkg...> | 所有指定 Package 校验通过才打印任何路径 |
| fusesoc --single | Root-only，保留独立行为 |
| update | 按授权范围接受新 Revision，范围外校验；新增 Path 锁定；范围外 Unlocked 保留并警告 |
| clone | 原有范围显式解锁为 null，不新增字段 |
| snapshot | 原 Git 工作流，受影响 Path 子依赖按目标内容锁定；不接受无关变化 |
| packages / parents / config / audit / vendor / clean / init / completion / plugins | 按原有职责，无新增强制内容校验保证；不要宣称所有元数据命令都完全无副作用 |

原子 Writer 的外部边界：必要前置检查失败保留旧 Lock；成功替换后若后续 Checkout 失败则保留新 Lock 并返回非零；无跨资源事务回滚承诺。同名 revision/verify 插件被内置命令遮蔽，其他分发不变。

D2 退出：从入门到 Path 锁定、开发、迁移、CI 均有连贯可操作示例；命令描述不冲突，旧版工具不能被误作严格验证门禁。

## 12.5 D3 — Documentation Cleanup

1. 在独立提交中将整个 `book/content-revision/` 迁移至 `docs/development/content-revision/`，包含本计划、所有历史记录、验证 JSON 和其他实际文件；使用 git mv 或等价完整迁移，不删除证据。
2. 全仓库搜索旧路径引用，包括 README、开发说明、CI、脚本、测试文档和 Markdown 链接；修订相对路径及导航。若实际脚本存在硬编码路径，更新仅限文档位置所需引用，不改变程序行为。保留外部历史 commit permalink。
3. 在开发文档 README 标明用户手册入口和本目录的开发者定位；保持规范、决策、历史结果及未完成门禁可追踪。
4. 检查用户手册旧描述、重复段落、术语、示例、标题 anchor、SUMMARY 可达性。不要以删除既有功能说明来消除重复。
5. 构建 mdBook 并检查实际产物与内部链接；生成目录不提交。检查 git diff --check，记录执行命令与结果。

## 12.6 写作规则

- 英文用户手册，延续现有 Bender 的风格、Markdown 格式、标题层次及术语；开发任务书和历史记录可保留中文。
- 用户操作优先，概念解释与命令参数各自有明确主页面；其他页面简述并链接，避免重复维护同一长段规范。
- 示例命令及 flags 对照当前源码和 `--help`，示例 YAML 必须可解析；区分示意输出和真实测试结果。
- 明确普通校验、严格校验、显式更新、解锁及只读操作；不要以“reproducible”替代实际保证。
- 保持 Git-only 工作流说明，不引入未经实现的 Opt-in、历史恢复、额外字段、插件别名或新的 CLI 选项。
- 任何用户可见行为差异首先核对实现；发现新问题记录到风险/评审，不在文档任务中擅自改变规范。

## 12.7 验收与交付

| ID | 验收项 |
| :--- | :--- |
| DOC-01 | 两个新增页面均进入 SUMMARY，概念/工作流索引链接有效 |
| DOC-02 | 所有相关既有页面与当前实现一致；无仅 Git 锁定、Path 可历史恢复等错误表述 |
| DOC-03 | 最小 Path 示例使用当前 fork 二进制实际跑通，预期 Mismatch、Update 恢复及 Strict Verify 行为正确 |
| DOC-04 | Clone、Snapshot、选择性更新、只读 Verify、Filelist 及所有 Target 说明与已有规范/测试一致 |
| DOC-05 | CI 示例不使用不支持本功能的旧版作为校验工具；锁缺失不隐式生成，记录 Verified Revision 的局限 |
| DOC-06 | 命令说明及已有导航/功能内容保留，重复说明归入主章节 |
| DOC-07 | 开发文档完整迁移，验证证据保留，旧路径引用已检查 |
| DOC-08 | mdBook 构建成功、内部链接和 anchor 检查通过、git diff --check 通过 |
| DOC-09 | 不修改功能实现、协议和发布状态；Windows/macOS 门禁仍明确待确认 |

建议执行：

```sh
mdbook build book
git diff --check
```

另行检查相对 Markdown 链接及生成 HTML 的 anchor（mdBook build 本身不等同于完整链接检查）。如本机缺少 mdBook 或当前 fork 二进制，记录阻塞和未执行的验收项，不标记通过。

提交顺序：

- D1: `docs: integrate content revision concepts`
- D2: `docs: document content locking workflows`
- D3: `docs: separate development and user documentation`

每阶段提交可独立审阅；D1/D2 不提前移动开发文档。最终在开发文档 README 或本计划中记录实际提交 SHA、验收结果和剩余问题。P4 既有实现验证结果不因本次文档重构而失效，也不将文档通过等同于正式发布。
