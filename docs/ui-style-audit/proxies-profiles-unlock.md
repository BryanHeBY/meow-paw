# 代理、配置与线路检测的组件样式对照

归档 MVR 使用 1ae5753c1b92bac62bf88ff1cdc4efee9fdc989b；Paw 取 692cd286266966c050157a0a18a0d6fd2223c3d0。MVR 的表格描述 React/MUI 样式；Paw 的表格描述 GPUI 布局。物理像素测量单列在最后。仅做检查与记录，未调整响应式断点。

## 读表与共享控件

- 以下字号/字重/行高依次以 `14/400/20` 表示。长度按 px，间距四数顺序为上、右、下、左；两数依次为上下、左右。MVR 的 spacing 以默认单位 8 换算，圆角基数 4；rem 按默认根字号 16 换算。Paw 的 xs/sm 分别是 0.75/0.875 rem，并不同时规定行高；其默认 rem 取 16 做单位换算。Paw `px(...)` 是逻辑像素。
- 两端未逐项覆写的字体族均沿用应用 UI 字体。MVR 声明顺序为系统 Apple 字体、BlinkMacSystemFont、Microsoft YaHei UI、Microsoft YaHei、Roboto、Helvetica Neue、Arial、sans-serif、Apple Color Emoji；Windows 另加 twemoji mozilla，用户字体可前置。Paw 在 Linux 按已安装字体优先匹配 Inter、Adwaita Sans、Noto Sans、Noto Sans CJK SC、Source Han Sans CN、Ubuntu、Cantarell、DejaVu Sans，另有 CJK/Emoji 后备；Windows 与 macOS 使用各自列表。选中了哪种字体、单个汉字实际命中哪个字面均未从截图反推。M: pages/_theme.tsx:6、pages/_layout/hooks/use-custom-theme.ts:179；P: theme.rs:5、theme.rs:37、src/view.rs:3572。
- 下表的“继承”指该元素无局部声明；“默认”指已查组件库的标准路径。未注明的外边距、字号、字重、行高等不代表实测为零。宽随容器、高随内容均无固定 px。单位与父控件默认值不能用来推断文字实际着墨边界。
- 下文 M 路径相对 MVR `src/`，P 路径相对 [Paw src/view](../../src/view)，`src/view.rs` 相对 Paw 根。MUI 引用为归档 `node_modules/.pnpm/@mui+material@9.4.0_*/node_modules/@mui/material` 内路径；GPUI 引用为 `gpui-component-0.11.0/src`。每行末列按照 M、P 顺序列出位置。

| 组件 | MVR | Paw | 源码位置 |
|---|---|---|---|
| 基本色，浅 / 深 | 字 #102A43/#E8F2FA，次字 #526B7A/#9DB6C6，主色 #006BB8/#2CB5FF，画布 #EAF8FF/#0B1720。成功 #14743B/#33C377，警告 #A84407/#FFC774，错误 #BD2630/#FF6B70。纸面 #FFF/#152430，部分卡面局部覆盖。 | 字、次字、主色、画布、成功与左列同值。surface #FFF/#192B39，边线 #DCE5EE/#263646，divider #E9EFF5/#1E2C3A，警告 #8C4200/#FFC770，错误 #C22731/#FF6E73。选中卡对成功、错误等文字另调对比度。 | M pages/_theme.tsx:6、pages/_layout/hooks/use-custom-theme.ts:188；P appearance.rs:30、appearance.rs:84 |
| 页头、主标题 | 基础 header 声明 58 高，padding 0/20，margin 0/auto，底线 1；标题 20/700，Typography 默认 body1 行高 1.5，即 30。Proxies、Profiles 在 full 容器，Unlock 默认容器 section 上下 10、内容左右各 10。 | 页头最小高 58，padding 8/16，gap 8，折行，底线 1；标题 20/700/28，截断。固定工具栏另有 padding 8/16、底线 1。 | M components/base/base-page.tsx:23、assets/styles/page.scss:6、pages/proxies.tsx:145、pages/profiles.tsx:722、pages/unlock.tsx:235；P page_shell.rs:19、typography.rs:5 |
| 常用按钮 | small contained / outlined / text 默认 13/500/1.75（22.75），min-width 64，padding 各为 4/10、3/9、4/5；outlined 边框 1。图标按钮与 ButtonGroup 有自己的覆盖。 | standard 32 高、min-width 32，水平 12；compact 26 高、min-width 26，水平 8；字 14 或 13/500/20，圆角 md、图文 gap 4。次按钮边 1、常态 surface，悬停 hover + accent、焦点 focus 线；禁用 canvas + muted。图标按钮 32 或 26 正方形，水平 padding 0，图标 15。 | MUI styles/createTypography.js:69、Button/Button.js:96、Button/Button.js:201；P controls.rs:10、controls.rs:40、controls.rs:176 |
| 菜单与通用弹窗 | dense MenuItem 默认 14/400/1.43、min-height 32、padding 4/16。BaseDialog 标题 h6 默认 20/500/32、padding 16/24；正文一般 20/24，紧跟标题且无分隔线时上 0；页脚 padding 8。主题把 Dialog paper 背景设为 surface，Paper 边框颜色存在全局覆盖。 | 原生 PopupMenu 默认内壳 padding 4、纵间距 2、宽 8–31.25 rem、最大高 min(半窗,28.125 rem)，单项字号 sm、上下 0，常规项高 1.625 rem、小项 1.25 rem；局部菜单可覆盖。通用弹窗圆角 xl、1 线、surface 背景，标题 16/700/继承，右 32、底 8、底线 1；阴影向下 8 模糊 24。 | M components/base/base-dialog.tsx:49、pages/_layout/hooks/use-custom-theme.ts:301；MUI DialogTitle/DialogTitle.js:33、DialogContent/DialogContent.js:43、DialogActions/DialogActions.js:40、MenuItem/MenuItem.js:132；P dialog.rs:14；GPUI menu/popup_menu.rs:1338、1597、1633 |

## 代理

| 组件或状态 | MVR | Paw | 源码位置 |
|---|---|---|---|
| 模式、工具栏 | 模式按钮组 small；当前 contained、其余 outlined。主工具行 gap 8，链式代理左 margin 8。Provider 入口有数据才显示，异常时 disabled 仍用 warning 描边与文字。 | 模式分段按钮 compact，局部水平 8；当前字 accent，底 surface。搜索、测速设置、Provider、链、列数工具同排；全窗宽 <680 把工具移到第二栏；<820 用组跳转菜单。 | M pages/proxies.tsx:169、components/proxy/provider-button.tsx:137；P pages/proxies.rs:61、pages/proxies.rs:731、proxy_toolbar.rs:119、controls.rs:215 |
| 组标题与成员计数 | 标题外套 padding 4/8，内按钮占高 100%、圆角 8、dense 默认 4/16，浅白深 #282A36。名称 16/700/24，副标题 13/继承，ellipsis。类型标签 10/继承/15，padding 0/4，圆角 4，1 线（主色 50%），字主色 80%，右 margin 8。工具带高 36、gap 4、置右时左 margin 16。计数用 small Chip，高 24，主色底 10%。 | 容器 padding 8/12，圆角 lg、1 线，surface，gap 8，可折行；名称区域 min-width 120，标题沿用根 14，加粗 700，副标题 xs/muted。类型标签 10.5/继承/14、padding 1/5、canvas 底、圆角 sm。按钮间 4；计数外位高 26、min-width 30，胶囊 padding 4/8，12、accent/accent_fill。更多按钮展开 URL、详情、组筛选。 | M components/proxy/proxy-render.tsx:60、142、190、317，components/proxy/proxy-group-tools.tsx:137；P pages/proxies.rs:526、585，src/view.rs:4372 |
| 网格与单列 | 自动列数以 body 宽：<600 一列、≥600 两列、>1024 三列、>1450 四列、>1920 五列；手动 1–5 优先。多列行高 56，padding 0/16，margin 4/0，gap 8。单列切换为独立列表样式，按钮 40 高、底 margin 8，外层左 padding 16。 | 自动以全窗宽，二列起点 **760**，其余上界相同，支持用户覆盖。行高 56，各轴 gap 8；缺列用空轨占位。单列继续使用同一张 56 高卡。 | M components/proxy/use-render-list.ts:91、346，components/proxy/proxy-render.tsx:280、297，components/proxy/proxy-item.tsx:73；P src/view.rs:4389、pages/proxies.rs:196、623、pages/proxies/tile.rs:252 |
| 节点卡与选中 | 多列 dense 按钮 padding 4/8/4/12，高 56，圆角 6，普通底 #FFF/#24252F；selected 左 margin −3，宽额外 +3，左线 3；选中底主色叠 15%/35%。悬停替换检测/选中符号，预设成员可隐藏右侧，无法解析则禁用。 | 高 56、宽满、圆角 6，普通 surface。选中色条 3 绝对定位于**卡内**，底 #C7E3F4/#1D5678；选中和重测是独立点击区，双方焦点边 1，悬停 tint 9%。 | M components/proxy/proxy-item-mini.tsx:40、54、157；P pages/proxies/tile.rs:173、183、252、312 |
| 节点名、协议与 UDP | 名称 body2 = 14/400/20.02，text.primary，单行省略。标签行上 margin 4；标签 10/继承/15，padding 0/4，右 margin 4，上 margin auto，border 初值 1 solid #CCC，圆角 4。WebKit 中四边实为 #CCC；字色是 text.primary（亮 #102A43、暗 #E8F2FA）。 | 名称 14/继承/18，text；名称区 padding 0/4/0/15，列间 gap 3。标签高 17，10/继承/13、水平 4、圆角 4、边 1；浅描边为 text 的 58%，深 #CCC。标签间 gap 4。 | M components/proxy/proxy-item-mini.tsx:84、100、235；P pages/proxies/tile.rs:113、192、217 |
| 延迟、加载、失败和钉选 | 结果显式 14、主题字体、padding 2/4、圆角 4，外层左 margin 4；测量 <250 成功、250–399 主色、≥400 警告；timeout/error 错误色，加载 spinner；未测且选中可见 16 勾。固定成员可见 12 图钉，距右、上各 −5。 | 结果 14/继承/19，等宽数字特性；检测位宽 64、最多卡宽 42%，padding 0/12/0/3；1–249 成功、250–399 主色、400–799 警告、≥800 错误；排队/无数据 muted、测试中 accent、失败 error，已选额外调色。钉选用名称旁的 compact_chip。 | M components/proxy/proxy-item-mini.tsx:63、157、199、228，services/delay.ts:425；P pages/proxies/tile.rs:51、227、240、275，src/view.rs:4551，appearance.rs:84 |
| 搜索、筛选与字母导航 | 各组搜索输入 MUI small/outlined；input padding 5.2/8。组导航绝对定位在右侧，垂直居中，max-height 70vh，padding 2、gap 2，按钮 28²、12/600、padding 0；hover 为 primary.light/contrastText。 | 页搜索区 padding 8、gap 8、1 线、圆角 md；组过滤/测速 URL 在标题下展开。组导航占宽 32，右 padding 4，gap 2，按钮 28²、12/500、1 透明线，hover accent/accent_fill；折叠菜单最大 310×280。 | M components/proxy/proxy-group-tools.tsx:98、121，components/proxy/proxy-group-navigator.tsx:94；P proxy_toolbar.rs:79、pages/proxies.rs:585、714、proxy_group_navigation.rs:34、103 |
| 链路、Provider、空状态 | 链路分栏 gap 16，右宽 400、min 300；组名 16/600，组选择项 14、上下 8，重复项顶部显示 3s 警告；链警告内容宽 xs 320/sm 420；Provider Dialog fullWidth、maxWidth sm。空态警报 outlined、max-width 640、操作 gap 8。 | 链编辑器与 Provider 均用 640 宽 themed dialog；Provider 页脚关闭，组列数用原生菜单 checked。空数据/无匹配用统一空面板；库存过期、来源错误显示 muted/sm 提示并限制动作。 | M components/proxy/proxy-groups-chain.tsx:113、196、513、542，pages/proxies.tsx:214，components/proxy/provider-button.tsx:161、components/proxy/proxy-empty-state.tsx:62；P enhance_chain_dialogs.rs:770、proxy_toolbar.rs:190、259、pages/proxies.rs:781、811 |

## 配置（MVR「订阅」）

| 组件或状态 | MVR | Paw | 源码位置 |
|---|---|---|---|
| 输入、新建、粘贴、批量操作 | 导入行 content-box 高 36、外框实高 44（上 padding 8），margin 0/10/4/10；输入 small/outlined，粘贴/清空图标 padding 4；Import/New 是 small/contained，圆角 6。页头常态/批量工具 gap 8，选择计数次字。 | URL 输入高 32、flex 伸缩；粘贴 32 方形、独立控件；导入、新建同步 32 高。工具行 gap 8。过滤器 max-width 290，加搜索选项；代理更新和多选激活时 accent 字与线。批操作字 xs，忙/无选择禁用。 | M pages/profiles.tsx:727、789、836、866、889；P pages/profiles.rs:604、634、682、718、852，profiles_layout.rs:10 |
| 卡片网格、外框 | 滚动区左右 padding 10，高为父高−48。网格左右 padding 4、gap 8、底 margin 12；最小轨宽按 (容器宽−24)/4 限在 260…480，auto-fill，剩余均分。卡 padding 8/16、圆角 8、通常无描边，底 #FFF/#282A36；选中往左扩 3，主色左线 3。 | 按全窗减侧栏减 32 计算可用宽，轨宽也按 260…480、列间 8 算出，行列 gap 8。卡圆角 8、全周 1 divider，突出项左线 3、全周边色按状态；内容按钮及静态内容 padding 8/12，hover 用 hover。 | M pages/profiles.tsx:906、920，components/profile/profile-box.tsx:24、43；P profiles_layout.rs:14、43、53，profiles_layout/columns.rs:1，pages/profiles.rs:1298、1359 |
| 名称、元数据、流量 | 标题 h6 显式覆为 18/600/26（两种主题均已运行核对），宽为容器减 36，批选减 56。选中名 primary；其余 text.primary。元数据行高 26，来源与配额 14，时间为 12，暗色元数据取 secondary 的 65%；配额 LinearProgress determinate，无配额 opacity 0。 | 标题 14/600/18，最多两行；元数据 12/继承、muted，图标 13、gap 8。类型与状态行 gap 4；运行中 good/good_fill，下次会话及应用中 accent/accent_fill；圆标签 padding 1/8，12/500。用量条高 4。 | M components/profile/profile-item.tsx:594、728、768、831、845，components/profile/profile-box.tsx:10；P pages/profiles.rs:1167、1180、1223、1279，profiles_layout.rs:26、src/view.rs:3746 |
| 应用、批选、错误与更多菜单 | 切换遮罩覆盖卡、继承圆角，黑 10%+2 模糊，20 进度图标；批选 checkbox padding 2、右 margin 4、左 −8。卡右键菜单 min-width 120，dense 项 32 高，菜单上下 4，删除 error，按类型决定可用项。 | 使用状态色边线及芯片，无这套模糊遮罩；应用中优先 up、运行中 good、下次会话 accent。批量选中改标记色；更多与右键共用动作表，原生 compact 触发器 26；重命名错误 inline 14/error。 | M components/profile/profile-item.tsx:442、665、693、854；P pages/profiles.rs:39、484、1110、1314、1399，src/view.rs:3703 |
| 增强、编辑及确认 | 全局 Merge / Script 置于网格下，分隔线宽 100%−32，外 margin-top 12/bottom 10，gap 8；xs 单列、sm 起两列。增强卡的菜单 min 120、项 dense。新建/编辑资料对话框声明内容宽 375、max-height 80%、bottom padding 0；新建实测含滚动条的外框宽 423，正文计算宽 367。YAML／规则／代理／组编辑器使用 xl，工作区高 100vh−185。 | 增强入口放于工具栏菜单，含合并、规则、代理与组、链、脚本。上述原生增强对话框指定宽 640；文本区一处高 200，链面板多行区一处 110。编辑本地 YAML 是内页面板，文本区 240；导入本地 YAML 对话框宽 520，预览高 160。 | M pages/profiles.tsx:959、components/profile/profile-more.tsx:194、profile-viewer.tsx:259、editor-viewer.tsx:197、rules-editor-viewer.tsx:596、proxies-editor-viewer.tsx:355、groups-editor-viewer.tsx:511（后五项同 components/profile/）；P pages/profiles.rs:757、enhance_dialogs.rs:190、849、889、enhance_chain_dialogs.rs:173、766、782、profile_editor.rs:114、local_yaml_import.rs:105 |
| 来源信息、运行设置及删除 | 删除确认框内容 xs 320、sm 420、body2 可断词；订阅二维码弹窗 maxWidth xs、白底 padding 16、图 256²；日志查看区高 300。 | 查看路径宽 520；重命名宽 460、删除确认宽 480、批删宽 420，均使用上文公共标题。删除按钮 error 边、error_fill 底，hover 反色。运行设置按钮展开同页面板，显示当前生效配置和运行摘要。未确认同页二维码对应。 | M components/profile/profile-item.tsx:965、profile/qr-viewer.tsx:17、profile/log-viewer.tsx:34（后二项位于 components/）；P pages/profiles.rs:383、426、504、896，controls.rs:105，profiles_runtime.rs:39 |

## 线路检测（MVR「解锁测试」）

| 组件或状态 | MVR | Paw | 源码位置 |
|---|---|---|---|
| 顶部入口、网络未就绪、进度 | 单个 small/contained「测试全部」，操作容器 gap 8；空清单或单测/全测运行时禁用，运行中 16 spinner。空清单时半高容器居中。 | 两个分段页签：流媒体、节点 204。传入宽度是工作区宽减 32；不足 470 时页签移入独立工具栏并纵向 gap 8。媒体有全部/取消/清除、状态说明、计数及 6 高进度条，摘要卡 padding 16、gap 8。 | M pages/unlock.tsx:235、264；P src/view.rs:3496、pages/unlock.rs:277、315、367、418、460 |
| 媒体网格、卡面与左条 | 用视口下的 MUI xs/sm/md 切 1/2/3 列，应用自定义 sm 650、md 900；Grid 的 spacing 1.5（12）。Card 占网格高 100%、圆角 8，outlined，声明左线 4 跟状态色；浅 #FFF、深 #282A36；hover 主色浅/深变体叠 5%。内体 padding 10.4。Pending 实测四边均用全局 Paper 边色 #B5D8EC/#2C4A60，左 4、其余三边各 1。 | 按**内容宽**算列，floor((宽+12)/257)，范围 1…3；两列起点 502、三列 759。两轴 gap 12；卡位置相对、圆角 8、边 1 divider、padding 12、内部纵 gap 8，高随内容，独立 3 宽状态条。深底 #192B39。 | M pages/unlock.tsx:276、279、297、pages/_layout/hooks/use-custom-theme.ts:158、188、301；P pages/unlock.rs:269、483、518、535，src/view.rs:3720 |
| 名称、分类与重测 | 名称 subtitle1 覆为 16/600/28，text.primary；标题行两端对齐。重测 outlined、32²、圆形，忙时禁用，刷新图标忙时每秒转一圈。 | 标题 14/700/继承，分类 12/继承、muted，两者间 2。重测走 compact 图标按钮，26²、图标 15、圆角 md、描边 1，不能请求时禁用。 | M pages/unlock.tsx:298、305、316；P pages/unlock.rs:543、553、569、576，src/view.rs:3840，controls.rs:186 |
| 状态、地区、分隔与时间 | 状态/地区行 gap 8，可换行；small Chip 高 24，字号 13、行高 1.5，Pending 正常字重，其余 bold；不同状态带图标。地区 outlined/info。底部 dashed 分隔线，左右 margin 8，底栏 padding 1.6/12，时间 0.7rem（11.2）/400/1.66，靠右。 | 状态 pill padding 2/8，12/500，底色随状态，图文 gap 声明 5，状态与区域 gap 4；地区用 compact_chip。底部为实线 1 divider、上 padding 8、上 margin auto；时间/详情 12、muted，数字 tnum，内容 flex 对齐。 | M pages/unlock.tsx:349、367、378；MUI Chip/Chip.js:77、150；P pages/unlock.rs:504、593、612 |
| 成功、限制与失败 | Yes 成功、No/Failed/Blocked 等错误、Soon/Risky 警告、Completed info、Pending 默认灰；状态芯片与边线为两个映射，部分失败类别仅芯片变色。单次探测异常另走错误通知。 | 已解锁 good；仅原创 up + warn_fill；未验证 warn；受阻/失败/超时 error；检测中 accent；待执行/取消 muted + canvas。左条取状态前景，胶囊取对应背景。 | M pages/unlock.tsx:183、196、223；P pages/unlock.rs:215、503、535 |
| 节点 204 子面板 | 此归档 Unlock 页面从“全部检测”直接进入每个媒体服务的测试；未找到同页 204 页签。 | 组按钮 padding 8/12、圆角 md、焦点 accent 线 2；摘要、操作与组按钮 gap 12/8，进度条高 6。结果各行上下 padding 12、非首行顶线 1；Google/Cloudflare 各列 min-width 140、间距 12，可换行，标签 12/500、padding 2/8，成功 good、失败 error、待测 muted。 | M pages/unlock.tsx:235–403；P pages/unlock.rs:653、713、768、893、912 |

## 原始窗口核对

所有区间采用左闭右开、上闭下开；逻辑间距声明和截图中两行可见卡面之间的距离单独记录。标题栏和工具栏不同，跨应用的全窗 y 差异不能直接归因于卡片 padding。

| 浅色窗口中的部件（默认 1120×738） | Paw | MVR | 原图 |
|---|---|---|---|
| 同一份本地配置的首张选中卡 | 220,509) × [163,217)，289×54 | [211,506) × [147,245)，295×98 | [Paw（`paw-light-1120x738-profiles.png`） · MVR（`1120-profiles.png`） |
| 媒体检测待执行，首列首卡 | 220,507) × [192,329)，287×137；其下一行从 y=341 开始，卡面间 12 | [210,502) × [109,213)，292×104；其下一行从 y=223 开始，卡面间 10 | [Paw（`paw-light-1120x738-unlock.png`） · MVR（`1120-unlock.png`） |
| Tokyo A 同组 SOCKS5 失败 | 选中 284×56；间距 8；色条 3；同名徽章 45×17 | 选中 293×56；间距 8；色条 3；同名徽章 44×17 | 坐标、取样脚本及九张原图（`node-geometry.md`） |
| 640×600 同名六成员 | 1 列，首卡 562×56；六项占高 376 | 2 列，首卡 203×56；六项占高 184 | 原图与测量条件（`node-geometry.md`） |
| 640×600 本地配置首卡 / 媒体首卡 | 269×54 / 267×137，媒体两列 | 414×98 / 411×104，媒体一列 | Paw 配置（`paw-light-640x600-profiles.png`） · MVR 配置（`640-profiles.png`） · Paw 媒体（`paw-light-640x600-unlock.png`） · MVR 媒体（`640-unlock.png`） |
| 520×520 本地配置首卡 / 媒体首卡 | 426×54 / 426×137，媒体一列 | 294×98 / 291×104，媒体一列 | Paw 配置（`paw-light-520x520-profiles.png`） · MVR 配置（`520-profiles.png`） · Paw 媒体（`paw-light-520x520-unlock.png`） · MVR 媒体（`520-unlock.png`） |

配置及媒体卡使用截图原始 RGB 扫描：从卡面内部种子向四边查找画布色 #EAF8FF；数值包含边框。十二帧读数与原图哈希（`css-profile-unlock-geometry.json`） · 取样脚本（`measure-profile-unlock.py`）

配置首卡的标题和元数据不同（Paw 展示运行和下次会话，MVR 另有日期）；媒体首项为 Paw Netflix、MVR Bahamut Anime，均为未测试状态。这些对照量的是相应容器。新建资料弹窗、代理展开态均有 WebKit 运行采集；仅具源码证据的其余弹窗和菜单按声明记录。

## MVR 原生 WebKit 的计算样式

以下均取自同一归档二进制窗口的 DOM。数据文件的 properties 给出属性顺序；nodes[n].style 指向 styles 中的对应记录。节点 box 为窗口坐标 x、y、宽、高（CSS px），包含 padding 和实际可见边框。内联文字的 DOM 盒和基线高度可能小于 CSS line-height；前文的截图着墨测量另有定义。浅色和深色在下列尺寸上相同，发生变化的颜色另列出。

| 状态与节点索引（1120×738） | WebKit 实际计算结果 |
|---|---|
| 代理 / Main 组标题，展开态 #118、124、128、129、132 | 容器 903×68.02，padding 4/16，border 0、radius 8；Main 字 16/700/24，组当前名称 13/400/18.59。Selector 48×17，10/400/15、padding 0/4、右 margin 8、边 1/r4；单个内联图标按钮 28²、padding 5、圆形，图标 18。 亮色（`1120-proxies-expanded.json`） · 暗色（`1120-proxies-expanded.json`） |
| 代理 / Tokyo A 与 Socks5，#183、185、187 | 卡框 (213,179,293.33,56)，border-box、padding 4/8/4/12、margin-left −3、左线 3 色 #006BB8/#56C3FF、圆角 6；选中背景 rgba(0,107,184,.15)/rgba(44,181,255,.35)。Tokyo A 14/400/20.02，DOM 盒 50.45×20.02。Socks5 盒 44×17、内容 34×15，10/400/15；上下 padding 0、左右 4、右 margin 4、四边均 1 solid #CCC，字 #102A43/#E8F2FA。 亮色（`1120-proxies-expanded.json`） · 暗色（`1120-proxies-expanded.json`） |
| 配置 / 导入行、输入与按钮，#112、114–116、119–120 | 行边界 899×44，CSS 内容高 36，上 padding 8；输入外壳 755×33.38，编辑区 721×33.38，字号 16/400/23，padding 5.2/10。粘贴按钮 26²；导入（禁用）与新建各 64×30.75，13/500/22.75，padding 4/10、左 margin 8、圆角 6。禁用字/底为浅色黑 26%/12%，暗色白 30%/12%。 亮色（`1120-profiles.json`） · 暗色（`1120-profiles.json`） |
| 配置 / 选中卡与标题，#124、129 | 卡框 294.66×98，padding 8/16、左 margin −3、左线 3、圆角 8。标题 18/600/26，字 #006BB8/#2CB5FF；暗色卡底 #282A36，元数据字 rgba(157,182,198,.65)。 亮色（`1120-profiles.json`） · 暗色（`1120-profiles.json`） |
| 配置 / 新建资料弹窗，#158–160、237–239 | 外框 423×674、margin 32、radius 4；标题区高 64，字 20/500/32、padding 16/24。正文 border box 423×557.5，WebKit 的 content-box 宽为 367（声明 375，内有滚动条），padding 0/24；页脚 423×52.5、padding 8；取消与保存 64×36.5，14/500/24.5。520×520 时同宽，框高 456、正文高 339.5。 亮色（`1120-profiles-new.json`） · 暗色（`1120-profiles-new.json`） · 520 窗口（`520-profiles-new.json`） |
| 媒体 / 网格与待检测卡，#107–110 | 首轨 291.66×101.53，首卡 border box 291.66×103.53，content-box 286.66×101.53。网格 gap 12，卡上下各多 1 px 边，距下一行卡面 10；左 4、上右下各 1 solid，四边均 #B5D8EC/#2C4A60，圆角 8。卡内体 padding 10.4。 亮色（`1120-unlock.json`） · 暗色（`1120-unlock.json`） |
| 媒体 / 名称、重测、待检测、时间，#112、114、117、120、122 | 名称 16/600/28。重测 32²、padding 3/9、1 线、radius 50%。带图标状态框 73×24，13/400/19.5、radius 16，底为黑 8%/白 16%。虚线高 1、左右 margin 8；时间 11.2/400/18.592、次字色。 亮色（`1120-unlock.json`） · 暗色（`1120-unlock.json`） |
