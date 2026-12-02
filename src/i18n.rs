//! Launch-time locale selection and the shell's typed message catalog.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    En,
    ZhCn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    AppTitle,
    NavigationMenu,
    CollapseNavigation,
    AutomaticNavigationWidth,
    MovePageUp,
    MovePageDown,
    RestoreNavigationOrder,
    NavigationSaveFailed,
    BackToTop,
    SearchOptions,
    SearchMatchCase,
    SearchWholeWords,
    SearchRegex,
    SearchInvalidRegex,
    ClearSearch,
    HomeCustomizeCards,
    HomeCardsReset,
    ConnectionsColumnsReset,
    HomeCardsSaveFailed,
    HomeEngineInfo,
    HomeSystemInfo,
    HomeCoreVersion,
    HomeUptime,
    HomeRulesCount,
    HomeRestartEngine,
    HomeRestartRequested,
    HomeRestartFailed,
    HomeOperatingSystem,
    HomeRunningMode,
    HomeManagedSidecar,
    HomeSelectGroup,
    HomeSelectNode,
    HomeTestActiveNode,
    HomeRouteSwitchFailed,
    HomeRouteProbeFailed,
    HomeRouteSortDefault,
    HomeRouteSortDelay,
    HomeRouteSortName,
    HomeTrafficRange1m,
    HomeTrafficRange5m,
    HomeTrafficRange10m,
    HomeActiveConnections,
    HomeAllCardsHidden,
    HomeAllCardsHiddenDetail,
    LocalFile,
    ProxyColumns,
    ProxyColumnsAuto,
    ProxyPinned,
    ProxyUnfix,
    ProxyUnfixFailed,
    ProxyFilterPlaceholder,
    OpenProfiles,
    OpenLogs,
    ProfileSaved,
    ProfileMoreActions,
    ProfileEnhanceTools,
    ProfileOpenWebsite,
    ProfileMoveUp,
    ProfileMoveDown,
    ProfileSelectMode,
    ProfileSelectDone,
    ProfileSelectAll,
    ProfileUpdateSelected,
    ProfileDeleteSelected,
    ProfileDeleteSelectedConfirm,
    ProfileUpdateViaProxy,
    ProfilePasteUrl,
    RuntimePreviewModal,
    RuntimeActiveProfile,
    RuntimeGroupsCount,
    RuntimeNodesCount,
    RuntimeRedactedNote,
    ConnectionsViewList,
    ConnectionsViewTable,
    ConnectionsColumns,
    ConnectionsCloseAll,
    ConnectionsCloseAllConfirm,
    ConnectionsClearClosed,
    ConnectionColHost,
    ConnectionColProcess,
    ConnectionColDlSpeed,
    ConnectionColUlSpeed,
    ConnectionColSource,
    ConnectionColDestination,
    ConnectionColType,
    ConnectionColStart,
    ConnectionFieldSniffHost,
    ConnectionFieldProcessPath,
    ConnectionFieldRulePayload,
    ConnectionFieldDnsMode,
    ConnectionFieldRemoteDestination,
    RuleRefreshAll,
    LogCopied,
    CopyLogLine,
    CopyFilteredLogs,
    LogJumpToLatest,
    SettingsBasic,
    SettingsAdvanced,
    CopyProxyEnv,
    CopyProxyEnvDescription,
    ProxyEnvironment,
    SettingsDns,
    SettingsDnsHint,
    ProxyEnvCopied,
    OpenConfigDir,
    OpenConfigDirDescription,
    ConfigDirOpened,
    ConfigDirUnavailable,
    ConfigDirOpenFailed,
    DefaultStartPage,
    DefaultStartPageDescription,
    DefaultProbeUrl,
    DefaultProbeUrlDescription,
    DefaultProbeTimeout,
    DefaultProbeSave,
    DefaultProbeSaved,
    DefaultProbeInvalid,
    SidebarLayout,
    SidebarLayoutDescription,
    LanguageLiveApplied,
    SettingsJumpResults,
    SettingsJumpHint,
    UnlockTabMedia,
    UnlockTabRoutes,
    UnlockMediaDescription,
    UnlockCheckAll,
    UnlockClearResults,
    UnlockRetry,
    UnlockRetest,
    UnlockStatusUnlocked,
    UnlockStatusOriginalsOnly,
    UnlockStatusUnverified,
    UnlockStatusBlocked,
    UnlockStatusChecking,
    UnlockRegion,
    UnlockCategoryStreaming,
    UnlockCategoryAi,
    UnlockCategoryPlatform,
    HomeSiteTest,
    HomeSiteTestAll,
    HomeSitesEdit,
    HomeSiteRemove,
    HomeSitesInvalid,
    HomeSitesAdd,
    HomeSiteName,
    HomeTrafficStyle,
    HomeTotalUpload,
    HomeTotalDownload,
    HomeSiteTestIdle,
    HomeIpInfo,
    HomeIpDetect,
    HomeIpDetecting,
    HomeIpFailed,
    HomeIpReveal,
    HomeIpHide,
    HomeIpCopied,
    HomeIpLocation,
    HomeIpAsn,
    HomeIpNeedEngine,
    EnhanceGlobalMerge,
    EnhanceProfileMerge,
    EnhanceRulesEditor,
    EnhanceValidatePreview,
    EnhanceSave,
    EnhanceSaveAndApply,
    EnhanceSaved,
    EnhanceSaveFailed,
    EnhanceBadgeEnhanced,
    EnhanceBadgeOriginal,
    EnhanceMergeHint,
    EnhanceRulePayloadPlaceholder,
    EnhanceRuleAdd,
    EnhanceRulePrepend,
    EnhanceRuleAppend,
    EnhanceRuleNoResolve,
    EnhanceRuleEmpty,
    EnhanceLogTitle,
    EnhancePreviewTitle,
    EnhanceAddRuleFromConn,
    EnhanceConnRuleTitle,
    EnhanceProxiesGroupsEditor,
    EnhanceTabCustomProxies,
    EnhanceTabCustomGroups,
    EnhanceProxyNamePlaceholder,
    EnhanceProxyYamlPlaceholder,
    EnhanceAddProxy,
    EnhanceGroupNamePlaceholder,
    EnhanceGroupMembersPlaceholder,
    EnhanceAddGroup,
    EnhanceProxyChain,
    EnhanceProxyChainHint,
    EnhanceProxyChainEnable,
    EnhanceProxyChainUndo,
    EnhanceProxyChainEmpty,
    EnhanceProxyChainAvailable,
    EnhanceScriptEditor,
    EnhanceScriptHint,
    BackupAndRestore,
    BackupAndRestoreDescription,
    BackupOpenDialog,
    BackupCreateLocal,
    BackupCreated,
    BackupFailed,
    BackupRestore,
    BackupRestored,
    BackupHistoryTitle,
    BackupHistoryEmpty,
    BackupWebDavTitle,
    BackupWebDavUrlPlaceholder,
    BackupWebDavUserPlaceholder,
    BackupWebDavPassPlaceholder,
    BackupWebDavTest,
    BackupWebDavUpload,
    BackupWebDavSuccess,
    LifecycleAutostart,
    LifecycleAutostartDescription,
    LifecycleAutostartFailed,
    SettingsSaveFailed,
    LifecycleSilentStart,
    LifecycleSilentStartDescription,
    LifecycleLightweightMode,
    LifecycleLightweightModeDescription,
    LifecycleLogFiles,
    LifecycleLogFilesDescription,
    LifecycleExportLogs,
    LifecycleClearLogs,
    LifecycleLogsExported,
    LifecycleLogsCleared,
    NetAdvTitle,
    NetAdvDescription,
    NetAdvOpenDialog,
    NetAdvTabRuntime,
    NetAdvTabBypassPac,
    NetAdvTabServiceTun,
    NetAdvAllowLan,
    NetAdvLiveReadOnly,
    NetAdvIpv6,
    NetAdvUnifiedDelay,
    NetAdvTcpConcurrent,
    NetAdvLogLevel,
    NetAdvFindProcess,
    NetAdvBypassTitle,
    NetAdvProxyGuard,
    NetAdvPacPreview,
    NetAdvCopyPac,
    NetAdvPacCopied,
    NetAdvServiceStatus,
    NetAdvServiceRunning,
    NetAdvServiceInstalled,
    NetAdvServiceNotInstalled,
    NetAdvServiceRecheck,
    NetAdvCopySystemdUnit,
    NetAdvUnitCopied,
    Home,
    Proxies,
    Profiles,
    Connections,
    Rules,
    Logs,
    Unlock,
    Settings,
    SearchSettings,
    NoMatchingSettings,
    Traffic,
    TrafficActivity,
    TrafficNoSamples,
    SessionTotal,
    Upload,
    Download,
    Memory,
    Stopping,
    ChooseEngine,
    ChooseProfile,
    ModeRule,
    ModeGlobal,
    ModeDirect,
    ActiveProfile,
    OverviewCurrentProfile,
    OverviewAppliedProfile,
    OverviewAwaitingProfile,
    OverviewProxyChecking,
    OverviewProxyOff,
    OverviewProxyOwned,
    OverviewProxyRecovery,
    OverviewProxyUnknown,
    OverviewProxyError,
    OverviewProxyReviewRecovery,
    OverviewProxyReviewError,
    OverviewStarting,
    OverviewNeedsAttention,
    OverviewEngineError,
    OverviewEngineErrorHint,
    OverviewEngineErrorDetails,
    OverviewStopped,
    OverviewNoListener,
    OverviewUnknownListener,
    OverviewUnknownProfile,
    ListenerAddressCopied,
    EnginePathCopied,
    ProfilePathCopied,
    EngineErrorCopied,
    OverviewNoRunningProfile,
    OverviewUnconfirmedProfile,
    OverviewNextProfile,
    OverviewRefreshSubscription,
    OverviewCurrentRoute,
    OverviewProxyMode,
    OverviewProxyModeWaiting,
    ProxyDesktopUnsupported,
    OverviewProxyModeRule,
    OverviewProxyModeGlobal,
    OverviewProxyModeDirect,
    OverviewRouteUnavailable,
    OverviewRouteSelections,
    OverviewLocateRoute,
    OverviewGlobalSelection,
    OverviewDirectRoute,
    Configuration,
    ProxyGroups,
    SelectedRoutes,
    Network,
    MeowEngine,
    ManagedSession,
    LocalListener,
    SystemProxy,
    ExistingSystemProxy,
    Copy,
    ShowDetails,
    HideDetails,
    Filter,
    JumpToGroup,
    Providers,
    ManageProviders,
    ProxySearch,
    ProxySearchClear,
    ProxySearchClose,
    ProviderLastUpdate,
    ProviderQuota,
    ProviderQuotaUnknown,
    ProviderTypeUnknown,
    ProviderEmpty,
    ProviderDataStale,
    ProviderDataUnavailable,
    ProviderReadRetrying,
    ProviderCountUnavailable,
    NoCandidateRoutes,
    SortDefault,
    SortLatency,
    SortName,
    Test,
    Refresh,
    ProviderNoUsage,
    ProviderAwaitingUpdate,
    ProviderRefreshing,
    ProviderRefreshAll,
    ProviderRefreshBatchLimit,
    ProviderRefreshProgress,
    ProviderRefreshSucceeded,
    ProviderRefreshFailed,
    ProviderRefreshUnknown,
    ProviderRefreshNotAttempted,
    ProviderRefreshRestartRequired,
    ProviderRefreshBusy,
    ProviderRefreshUnavailable,
    LatencyTestDescription,
    NoMatchingGroups,
    TryAnotherRoute,
    NoProxyGroups,
    StartToViewGroups,
    ProxyRoutesWaiting,
    ProxyRoutesWaitingDetail,
    ProxyRoutesRetry,
    Route,
    Routes,
    Groups,
    Node,
    Nodes,
    System,
    SystemProxyDescription,
    TunMode,
    TunDescription,
    ListenerDescription,
    Unmanaged,
    Unavailable,
    Loopback,
    KeepRunning,
    NoExecutableSelected,
    UnlockApplyProfile,
    UnlockChooseGroup,
    UnlockGroup,
    UnlockCancel,
    UnlockChecking,
    UnlockCancelling,
    UnlockUnsupportedCore,
    UnlockNoRoutes,
    UnlockComplete,
    UnlockRankDetail,
    UnlockCancelled,
    UnlockUnavailableDetail,
    UnlockPlatformUnavailable,
    UnlockPending,
    UnlockNotRun,
    UnlockPassed,
    UnlockTimedOut,
    UnlockCheckFailed,
    MeowExecutable,
    Browse,
    HideFullPath,
    ShowFullPath,
    CopyPath,
    Language,
    SettingsReadOnly,
    EngineLocked,
    SavedLanguage,
    CurrentLanguage,
    LanguageSystem,
    LanguageRestart,
    MixedProxyPort,
    SystemProxyHelp,
    SystemProxyChecking,
    SystemProxyUnavailable,
    SystemProxyOff,
    SystemProxyOn,
    SystemProxyActive,
    SystemProxyInactive,
    SystemProxyRecovery,
    SystemProxyBlocked,
    SystemProxyEnable,
    SystemProxyReviewEnable,
    SystemProxyConsentPrompt,
    SystemProxyConfirmEnable,
    SystemProxyCancelEnable,
    SystemProxyDisable,
    SystemProxyRestore,
    SystemProxyRefresh,

    MixedProxyPortHelp,
    MixedProxyPortCli,
    MixedProxyPortSave,
    MixedProxyPortSaved,
    MixedProxyPortConflictHelp,
    MixedProxyPortOpenSettings,
    EngineSession,
    MixedProxyPortInvalid,
    MixedProxyPortSaveFailed,
    Theme,
    ThemeLight,
    ThemeDark,
    ThemePreviewOverride,
    ThemeSaveFailed,
    ReduceMotion,
    ReduceMotionDescription,
    ReduceMotionSaveFailed,
    LanguageUnavailable,
    LanguageSaveFailed,
    TrayBehavior,
    TrayDescription,
    TrayDisabled,
    TrayUnavailable,
    TrayQuitDescription,
    ApplicationVersion,
    QuitApplication,
    QuitDescription,
    QuitPaw,
    NoProfileSelected,
    Subscription,
    ImportYamlCopies,
    DropYamlCopies,
    AttachLocalYaml,
    ImportingYamlCopies,
    PickYamlCopies,
    LocalYamlImportFailed,
    LocalYamlPickerFailed,
    ImportLocalYaml,
    AddSubscription,
    SubscriptionUrl,
    ProfileImport,
    ProfileNew,
    ProfileNewLocal,
    ProfileNewName,
    ProfileCreate,
    ProfileCreateInvalid,
    ImportSubscription,
    CancelSubscription,
    RenameSubscription,
    RemoveSubscription,
    DetachSubscription,
    SubscriptionDetached,
    ConfirmRemoveSubscription,
    RemoveSubscriptionDetail,
    SubscriptionRemoveBlocked,
    SubscriptionRemoveFailed,
    SubscriptionRemoved,
    SubscriptionName,
    SubscriptionNameTooLong,
    SaveSubscriptionName,
    SavingSubscriptionName,
    SubscriptionNameSaveFailed,
    DownloadingSubscription,
    LiveApplyWarning,
    NoLocalProfiles,
    ProfileNameFilter,
    NoMatchingProfiles,
    ProfileFilterDetail,
    ImportYamlDetail,
    SubscriptionDetail,
    LocalProfileSource,
    EditLocalProfile,
    EditLocalProfileWarning,
    EditLocalProfileOpenFailed,
    EditLocalProfileLoading,
    EditLocalProfileValidate,
    EditLocalProfileValid,
    EditLocalProfileInvalid,
    EditLocalProfileConflict,
    EditLocalProfileSave,
    EditLocalProfileSaving,
    EditLocalProfileSaved,
    EditLocalProfileSaveFailed,
    EditLocalProfileClose,
    RuntimeSettings,
    ShowRuntimeSettings,
    HideRuntimeSettings,
    RuntimeSettingsPrivate,
    RuntimeRoutingMode,
    RuntimeTunDisabled,
    SubscriptionManualOnly,
    SubscriptionAutoEnabled,
    SubscriptionEnableAuto,
    SubscriptionDisableAuto,
    SubscriptionSavingAuto,
    SubscriptionAutoSaved,
    SubscriptionAutoSaveFailed,
    SubscriptionAutoRefreshed,
    SubscriptionAutoRefreshFailed,
    SubscriptionLocalInterval,
    SubscriptionProviderInterval,
    Running,
    NextSession,
    Applying,
    Reload,
    ProfileApplyNeedsEngine,
    ApplyProfile,
    ApplyLive,
    Use,
    UseOnNextStart,
    ShowProfilePath,
    HideProfilePath,
    CopyProfilePath,
    Forget,
    LastStartDiagnostics,
    ChooseYaml,
    ChooseMeowExecutable,
    FilePickerFailed,
    FilePickerNoLocalFile,
    FilePickerCancelWait,
    FilePickerWaiting,
    ListSubscriptionsFailed,
    SubscriptionSaved,
    SubscriptionImportStarting,
    SubscriptionImportRunning,
    SubscriptionImportNotRunning,
    SubscriptionRefreshed,
    RefreshSubscriptions,
    SubscriptionBatchTitle,
    SubscriptionBatchSaveOnly,
    SubscriptionBatchCancel,
    SubscriptionBatchStopping,
    SubscriptionBatchDismiss,
    SubscriptionBatchNotStarted,
    SubscriptionBatchQueued,
    ApplyingRefreshedSubscription,
    SubscriptionRefreshedAndApplied,
    SubscriptionRefreshedNotApplied,
    SubscriptionRefreshedUnconfirmed,
    ChooseExistingYaml,
    InvalidSubscriptionUrl,
    SubscriptionDownloadFailed,
    SubscriptionTooLarge,
    SubscriptionInvalidText,
    SubscriptionInvalidProfile,
    SubscriptionNoProxies,
    SubscriptionSaveFailed,
    SubscriptionReadFailed,
    CheckSavedSubscription,
    CheckingSavedSubscription,
    SavedSubscriptionReadable,
    SubscriptionRefreshSaveFailed,
    SubscriptionWriteConflict,
    ActiveConnections,
    ActiveTab,
    ClosedTab,
    NoClosedConnections,
    NoClosedConnectionsDetail,
    LiveConnectionsUnavailable,
    LiveConnectionsUnavailableDetail,
    NoActiveConnections,
    ListenerConnectionsDetail,
    NoMatchingConnections,
    ConnectionFilterDetail,
    SortAscending,
    SortDescending,
    ConnectionSortOriginal,
    ConnectionSortDestination,
    ConnectionSortTotalData,
    ConnectionSortLiveRate,
    StartToViewConnections,
    DestinationColumn,
    ConnectionTransfersColumn,
    RouteColumn,
    RuleColumn,
    CloseConnection,
    CloseConnectionAction,
    CloseMatchingReview,
    CloseMatchingConfirm,
    CloseMatchingPending,
    CloseMatchingUnavailable,
    CloseMatchingCancel,
    CloseMatchingScope,
    ConnectionDetails,
    CloseDetails,
    Transport,
    UnknownValue,
    CurrentSampleTotals,
    ClosedSampleTotals,
    RuleSets,
    ReadRuleSets,
    ReadingRuleSets,
    RuleSetRefreshScope,
    RuleSetsNotLoaded,
    RuleSetsEmpty,
    RuleSetsUnavailable,
    RuleSetSource,
    RuleSetCount,
    RuleSetUpdated,
    RuleSetRedacted,
    RefreshRules,
    RuleLineColumn,
    RulePayloadFilter,
    NoMatchingRules,
    EmptyRuleSnapshot,
    EmptyRuleSnapshotDetail,
    TelemetryTransitionDetail,
    RuleFilterDetail,
    PreviousRulesPage,
    NextRulesPage,
    RuleTypeColumn,
    RuleMatchColumn,
    RulePolicyColumn,
    NoRuleSnapshot,
    RefreshRulesDetail,
    NoRunningSession,
    StartToViewRules,
    LogLevelAll,
    LogLevelDebug,
    LogLevelInfo,
    LogLevelWarn,
    LogLevelError,
    NoMatchingLogs,
    LogFilterDetail,
    ClearLogs,
    ClearLiveLogs,
    PauseLogs,
    ResumeLogs,
    LogNewestFirst,
    LogOldestFirst,
    LogsPausedCaption,
    PausedLogsEmpty,
    PausedLogsEmptyDetail,
    WaitingForLogs,
    WaitingForLogsDetail,
    StartToViewLogs,
}

impl Locale {
    pub fn unlock_manual_detail(self, route_limit: usize) -> String {
        match self {
            Self::En => format!(
                "Checks HTTPS connectivity to Google and Cloudflare through the first {route_limit} unambiguous proxy routes in a group."
            ),
            Self::ZhCn => format!(
                "使用组内前 {route_limit} 条可明确识别的代理路线，检测到 Google 和 Cloudflare 的 HTTPS 连通性。"
            ),
        }
    }

    pub fn subscription_interval(self, label: Message, minutes: u32) -> String {
        match self {
            Self::En => format!("{}: {} min", self.message(label), minutes),
            Self::ZhCn => format!("{}：{} 分钟", self.message(label), minutes),
        }
    }

    pub fn subscription_usage(self, used: &str, total: &str) -> String {
        match self {
            Self::En => format!("Reported usage: {used} / {total}"),
            Self::ZhCn => format!("订阅用量：{used} / {total}"),
        }
    }

    pub fn subscription_expiry(self, date_utc: &str) -> String {
        match self {
            Self::En => format!("Expires: {date_utc} (UTC)"),
            Self::ZhCn => format!("到期日期：{date_utc}（UTC）"),
        }
    }

    /// An explicit selection takes precedence even when it is unsupported.
    pub fn select(explicit: Option<&str>, system: Option<&str>) -> Self {
        explicit.or(system).map(Self::parse).unwrap_or(Self::En)
    }

    fn parse(name: &str) -> Self {
        // POSIX locale names can contain an encoding and a modifier. Neither
        // changes the language, and Windows uses hyphens instead of underscores.
        let base = name.split(['.', '@']).next().unwrap_or("");
        let normalized = base.replace('_', "-");
        if normalized.eq_ignore_ascii_case("zh-CN")
            || normalized.eq_ignore_ascii_case("zh-Hans")
            || normalized.eq_ignore_ascii_case("zh-Hans-CN")
        {
            Self::ZhCn
        } else {
            Self::En
        }
    }

    pub fn overview_route_excess(self, count: usize) -> String {
        match self {
            Self::En if count == 1 => format!("{count} more group"),
            Self::En => format!("{count} more groups"),
            Self::ZhCn => format!("另有 {count} 个代理组"),
        }
    }

    pub fn close_matching_count(self, count: usize) -> String {
        match self {
            Self::En if count == 1 => "Review 1 matching connection".into(),
            Self::En => format!("Review {count} matching connections"),
            Self::ZhCn => format!("确认 {count} 个匹配的连接"),
        }
    }

    pub fn close_matching_limit(self, max: usize) -> String {
        match self {
            Self::En => format!(
                "Narrow the filter to {max} connections or fewer to close matching connections."
            ),
            Self::ZhCn => format!("请将筛选结果缩小至 {max} 个连接以内，再关闭匹配项。"),
        }
    }

    pub fn close_matching_report(
        self,
        accepted: usize,
        gone: usize,
        failed: usize,
        unattempted: usize,
    ) -> String {
        match self {
            Self::En => format!(
                "Close requests: {accepted} accepted · {gone} skipped · {failed} failed · {unattempted} not attempted"
            ),
            Self::ZhCn => format!(
                "关闭请求：已接受 {accepted} · 已跳过 {gone} · 失败 {failed} · 未尝试 {unattempted}"
            ),
        }
    }

    pub fn connection_match_count(self, matched: usize, total: usize) -> String {
        match self {
            Self::En => format!("{matched} of {total} active"),
            Self::ZhCn => format!("{total} 个活动连接中匹配 {matched} 个"),
        }
    }

    pub fn closed_connection_count(self, matched: usize, total: usize, filtered: bool) -> String {
        match (self, filtered) {
            (Self::En, false) => format!("{total} closed"),
            (Self::En, true) => format!("{matched} of {total} closed"),
            (Self::ZhCn, false) => format!("{total} 个已关闭连接"),
            (Self::ZhCn, true) => format!("{total} 个已关闭连接中匹配 {matched} 个"),
        }
    }

    pub fn closed_connection_history_detail(self, limit: usize) -> String {
        match self {
            Self::En => {
                format!("Read-only · Up to {limit} closures observed in this session.")
            }
            Self::ZhCn => format!("只读 · 仅显示本次会话中观察到关闭的连接，最多 {limit} 条。"),
        }
    }

    pub fn rule_count(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} RULES"),
            Self::ZhCn => format!("{count} 条规则"),
        }
    }

    pub fn rule_match_count(self, matched: usize, total: usize) -> String {
        match self {
            Self::En => format!("{matched} of {total} rules"),
            Self::ZhCn => format!("{total} 条规则中匹配 {matched} 条"),
        }
    }

    pub fn rule_page_range(self, start: usize, end: usize, total: usize) -> String {
        match self {
            Self::En => format!("Showing {start}–{end} of {total} matches"),
            Self::ZhCn => format!("显示 {total} 条匹配结果中的第 {start}–{end} 条"),
        }
    }

    pub fn visible_log_count(self, visible: usize, retained: usize) -> String {
        match self {
            Self::En => format!("{visible} of {retained} retained entries visible"),
            Self::ZhCn => format!("保留 {retained} 条日志，显示 {visible} 条"),
        }
    }

    pub fn retained_log_count(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} retained entries"),
            Self::ZhCn => format!("保留 {count} 条日志"),
        }
    }

    pub fn traffic_chart_history(self, seconds: usize) -> String {
        match self {
            Self::En => format!("{seconds}s ago · gaps unavailable · grey zero"),
            Self::ZhCn => format!("{seconds} 秒前 · 空隙表示数据不可用 · 灰色表示零流量"),
        }
    }

    pub fn traffic_chart_peak(self, rate: &str) -> String {
        match self {
            Self::En => format!("{rate} shared peak · now"),
            Self::ZhCn => format!("共用峰值 {rate} · 现在"),
        }
    }

    /// Qualify a profile-row action with the name displayed on that row.
    pub fn profile_action_label(self, action: Message, profile: &str) -> String {
        let action = self.message(action);
        match self {
            Self::En => format!("{action}: {profile}"),
            Self::ZhCn => format!("{action}：{profile}"),
        }
    }

    pub fn message(self, key: Message) -> &'static str {
        match self {
            Self::En => english(key),
            Self::ZhCn => chinese(key),
        }
    }
}

fn english(key: Message) -> &'static str {
    match key {
        Message::AppTitle => "Meow Paw",
        Message::NavigationMenu => "Navigation options",
        Message::CollapseNavigation => "Collapse sidebar",
        Message::AutomaticNavigationWidth => "Use automatic sidebar width",
        Message::MovePageUp => "Move page up",
        Message::MovePageDown => "Move page down",
        Message::RestoreNavigationOrder => "Restore default page order",
        Message::NavigationSaveFailed => "Could not save navigation preferences.",
        Message::BackToTop => "Back to top",
        Message::SearchOptions => "Search options",
        Message::SearchMatchCase => "Match case",
        Message::SearchWholeWords => "Whole words",
        Message::SearchRegex => "Regular expression",
        Message::SearchInvalidRegex => "Invalid regular expression",
        Message::ClearSearch => "Clear search",
        Message::HomeCustomizeCards => "Customize cards",
        Message::HomeCardsReset => "Show all cards",
        Message::ConnectionsColumnsReset => "Reset columns",
        Message::HomeCardsSaveFailed => "Could not save Home card preferences.",
        Message::HomeEngineInfo => "Engine info",
        Message::HomeSystemInfo => "System info",
        Message::HomeCoreVersion => "Core version",
        Message::HomeUptime => "Uptime",
        Message::HomeRulesCount => "Rules",
        Message::HomeRestartEngine => "Restart",
        Message::HomeRestartRequested => "Restarting Meow engine…",
        Message::HomeRestartFailed => "Could not restart the Meow engine.",
        Message::HomeOperatingSystem => "Operating system",
        Message::HomeRunningMode => "Running mode",
        Message::HomeManagedSidecar => "Managed sidecar",
        Message::HomeSelectGroup => "Group",
        Message::HomeSelectNode => "Node",
        Message::HomeTestActiveNode => "Test delay",
        Message::HomeRouteSwitchFailed => "Could not switch the active route.",
        Message::HomeRouteProbeFailed => "Could not start a latency check.",
        Message::HomeRouteSortDefault => "Sort: default",
        Message::HomeRouteSortDelay => "Sort: delay",
        Message::HomeRouteSortName => "Sort: name",
        Message::HomeTrafficRange1m => "1m",
        Message::HomeTrafficRange5m => "5m",
        Message::HomeTrafficRange10m => "10m",
        Message::HomeActiveConnections => "Connections",
        Message::HomeAllCardsHidden => "All Home cards are hidden",
        Message::HomeAllCardsHiddenDetail => {
            "Use Customize cards in the header to show the panels you need."
        }
        Message::LocalFile => "Local file",
        Message::ProxyColumns => "Columns",
        Message::ProxyColumnsAuto => "Auto",
        Message::ProxyPinned => "Pinned",
        Message::ProxyUnfix => "Unpin",
        Message::ProxyUnfixFailed => "Could not unpin node.",
        Message::ProxyFilterPlaceholder => "Filter nodes (e.g. delay<200, type=vmess)",
        Message::OpenProfiles => "Open Profiles",
        Message::OpenLogs => "Open Logs",
        Message::ProfileSaved => "Saved",
        Message::ProfileMoreActions => "More actions",
        Message::ProfileEnhanceTools => "Enhance",
        Message::ProfileOpenWebsite => "Open website",
        Message::ProfileMoveUp => "Move earlier",
        Message::ProfileMoveDown => "Move later",
        Message::ProfileSelectMode => "Select",
        Message::ProfileSelectDone => "Done",
        Message::ProfileSelectAll => "Select all",
        Message::ProfileUpdateSelected => "Update selected",
        Message::ProfileDeleteSelected => "Delete selected",
        Message::ProfileDeleteSelectedConfirm => {
            "Remove inactive selected profiles? Active or applying profiles are kept."
        }
        Message::ProfileUpdateViaProxy => "Update via proxy",
        Message::ProfilePasteUrl => "Paste",
        Message::RuntimePreviewModal => "Redacted preview",
        Message::RuntimeActiveProfile => "Active profile",
        Message::RuntimeGroupsCount => "Proxy groups",
        Message::RuntimeNodesCount => "Proxy nodes",
        Message::RuntimeRedactedNote => {
            "Sensitive URLs, secrets, and server credentials are omitted."
        }
        Message::ConnectionsViewList => "List",
        Message::ConnectionsViewTable => "Table",
        Message::ConnectionsColumns => "Columns",
        Message::ConnectionsCloseAll => "Close all",
        Message::ConnectionsCloseAllConfirm => "Close all active connections?",
        Message::ConnectionsClearClosed => "Clear closed",
        Message::ConnectionColHost => "Host",
        Message::ConnectionColProcess => "Process",
        Message::ConnectionColDlSpeed => "DL Speed",
        Message::ConnectionColUlSpeed => "UL Speed",
        Message::ConnectionColSource => "Source",
        Message::ConnectionColDestination => "Destination IP",
        Message::ConnectionColType => "Type",
        Message::ConnectionColStart => "Started",
        Message::ConnectionFieldSniffHost => "Sniff host",
        Message::ConnectionFieldProcessPath => "Process path",
        Message::ConnectionFieldRulePayload => "Rule payload",
        Message::ConnectionFieldDnsMode => "DNS mode",
        Message::ConnectionFieldRemoteDestination => "Remote destination",
        Message::RuleRefreshAll => "Update all",
        Message::LogCopied => "Log entry copied.",
        Message::CopyLogLine => "Copy log entry",
        Message::CopyFilteredLogs => "Copy filtered logs",
        Message::LogJumpToLatest => "Jump to latest",
        Message::SettingsBasic => "Basic",
        Message::SettingsAdvanced => "Advanced",
        Message::CopyProxyEnv => "Copy proxy env",
        Message::ProxyEnvironment => "Proxy environment",
        Message::SettingsDns => "DNS overrides",
        Message::SettingsDnsHint => {
            "Enter the DNS settings as a YAML mapping, such as enable or nameserver. Per-profile overrides take precedence."
        }
        Message::CopyProxyEnvDescription => {
            "Copy terminal export commands for the local mixed proxy."
        }
        Message::ProxyEnvCopied => "Proxy environment commands copied.",
        Message::OpenConfigDir => "Open config folder",
        Message::OpenConfigDirDescription => {
            "Reveal Paw preferences and saved subscriptions in your file manager."
        }
        Message::ConfigDirOpened => "Opened configuration folder.",
        Message::ConfigDirUnavailable => "Configuration directory is unavailable in this session.",
        Message::ConfigDirOpenFailed => "Could not open the configuration folder.",
        Message::DefaultStartPage => "Default start page",
        Message::DefaultStartPageDescription => "Page opened when Paw launches without --page.",
        Message::DefaultProbeUrl => "Default latency test",
        Message::DefaultProbeUrlDescription => {
            "HTTPS endpoint and timeout (ms) used for proxy latency probes."
        }
        Message::DefaultProbeTimeout => "Timeout (ms)",
        Message::DefaultProbeSave => "Save",
        Message::DefaultProbeSaved => "Latency defaults saved.",
        Message::DefaultProbeInvalid => "Enter a valid https:// URL and timeout (500–15000 ms).",
        Message::SidebarLayout => "Compact sidebar",
        Message::SidebarLayoutDescription => "Keep the left navigation rail collapsed to icons.",
        Message::LanguageLiveApplied => "Applies immediately to the window and tray menu.",
        Message::SettingsJumpResults => "Matching settings",
        Message::SettingsJumpHint => "Use ↑/↓ and Enter to jump directly to a setting.",
        Message::UnlockTabMedia => "Media & AI unlock",
        Message::UnlockTabRoutes => "Route diagnostics (204)",
        Message::UnlockMediaDescription => {
            "Checks service availability and exit region through the active local proxy."
        }
        Message::UnlockCheckAll => "Check all",
        Message::UnlockClearResults => "Clear",
        Message::UnlockRetry => "Retry",
        Message::UnlockRetest => "Retest group",
        Message::UnlockStatusUnlocked => "Unlocked",
        Message::UnlockStatusOriginalsOnly => "Originals only",
        Message::UnlockStatusUnverified => "Unverified",
        Message::UnlockStatusBlocked => "Unavailable",
        Message::UnlockStatusChecking => "Checking",
        Message::UnlockRegion => "Region",
        Message::UnlockCategoryStreaming => "Streaming",
        Message::UnlockCategoryAi => "AI",
        Message::UnlockCategoryPlatform => "Platform",
        Message::HomeSiteTest => "Website latency",
        Message::HomeSiteTestAll => "Test all",
        Message::HomeSitesEdit => "Edit sites",
        Message::HomeSiteRemove => "Remove site",
        Message::HomeSitesInvalid => {
            "Enter a name and a unique HTTPS address for each site (up to 64)."
        }
        Message::HomeSitesAdd => "Add site",
        Message::HomeSiteName => "Site name",
        Message::HomeTrafficStyle => "Smooth curve",
        Message::HomeTotalUpload => "Total uploaded",
        Message::HomeTotalDownload => "Total downloaded",
        Message::HomeSiteTestIdle => "Click to test",
        Message::HomeIpInfo => "Exit IP",
        Message::HomeIpDetect => "Detect IP",
        Message::HomeIpDetecting => "Detecting…",
        Message::HomeIpFailed => "Lookup failed",
        Message::HomeIpReveal => "Show IP",
        Message::HomeIpHide => "Hide IP",
        Message::HomeIpCopied => "Exit IP copied",
        Message::HomeIpLocation => "Location",
        Message::HomeIpAsn => "ASN / Org",
        Message::HomeIpNeedEngine => "Start the engine to run checks via the local proxy.",
        Message::EnhanceGlobalMerge => "Global merge",
        Message::EnhanceProfileMerge => "Profile merge YAML",
        Message::EnhanceRulesEditor => "Rules editor",
        Message::EnhanceValidatePreview => "Validate & preview",
        Message::EnhanceSave => "Save",
        Message::EnhanceSaveAndApply => "Save & apply",
        Message::EnhanceSaved => "Enhancement saved.",
        Message::EnhanceSaveFailed => "Could not save enhancement.",
        Message::EnhanceBadgeEnhanced => "Enhanced",
        Message::EnhanceBadgeOriginal => "Original",
        Message::EnhanceMergeHint => {
            "Supports deep YAML merge plus prepend-rules, append-rules, prepend-proxies, and append-proxies."
        }
        Message::EnhanceRulePayloadPlaceholder => "Domain, IP CIDR, process name…",
        Message::EnhanceRuleAdd => "Add rule",
        Message::EnhanceRulePrepend => "Prepend",
        Message::EnhanceRuleAppend => "Before MATCH",
        Message::EnhanceRuleNoResolve => "no-resolve",
        Message::EnhanceRuleEmpty => "No custom rules yet.",
        Message::EnhanceLogTitle => "Enhancement log",
        Message::EnhancePreviewTitle => "Redacted enhanced YAML preview",
        Message::EnhanceAddRuleFromConn => "+ Rule",
        Message::EnhanceConnRuleTitle => "Create rule from connection",
        Message::EnhanceProxiesGroupsEditor => "Nodes & groups",
        Message::EnhanceTabCustomProxies => "Custom proxies",
        Message::EnhanceTabCustomGroups => "Custom groups",
        Message::EnhanceProxyNamePlaceholder => "Node name (e.g. ExitUS)",
        Message::EnhanceProxyYamlPlaceholder => "type: socks5\nserver: 127.0.0.1\nport: 1080",
        Message::EnhanceAddProxy => "Add node",
        Message::EnhanceGroupNamePlaceholder => "Group name (e.g. Streaming)",
        Message::EnhanceGroupMembersPlaceholder => "Comma-separated nodes or groups",
        Message::EnhanceAddGroup => "Add group",
        Message::EnhanceProxyChain => "Proxy chain",
        Message::EnhanceProxyChainHint => {
            "Select 2 or more nodes in order (Entry → Relay → Exit). Wires dialer-proxy automatically."
        }
        Message::EnhanceProxyChainEnable => "Enable chain",
        Message::EnhanceProxyChainUndo => "Undo / Clear chain",
        Message::EnhanceProxyChainEmpty => "No hops selected yet. Pick nodes below.",
        Message::EnhanceProxyChainAvailable => "Available nodes from running profile",
        Message::EnhanceScriptEditor => "Transform script",
        Message::EnhanceScriptHint => {
            "Sandboxed directives (no file/net access): set <path> = <json>, delete <path>, prepend_rule <r>, append_rule <r>, remove_rule <s>, rename_proxy <a> => <b>, drop_proxy <s>, set_dialer <n> = <v>."
        }
        Message::BackupAndRestore => "Backup & restore",
        Message::BackupAndRestoreDescription => {
            "Create portable local snapshots or sync over HTTPS WebDAV."
        }
        Message::BackupOpenDialog => "Manage backups",
        Message::BackupCreateLocal => "Backup now",
        Message::BackupCreated => "Local backup created.",
        Message::BackupFailed => "Backup operation failed.",
        Message::BackupRestore => "Restore",
        Message::BackupRestored => "Backup restored. Restart Paw to reload all preferences.",
        Message::BackupHistoryTitle => "Local backup history",
        Message::BackupHistoryEmpty => "No local backups saved yet.",
        Message::BackupWebDavTitle => "WebDAV sync (HTTPS only)",
        Message::BackupWebDavUrlPlaceholder => "https://dav.example.com/paw/",
        Message::BackupWebDavUserPlaceholder => "Username",
        Message::BackupWebDavPassPlaceholder => "Password (used for this action, never logged)",
        Message::BackupWebDavTest => "Test connection",
        Message::BackupWebDavUpload => "Upload backup",
        Message::BackupWebDavSuccess => "WebDAV operation succeeded.",
        Message::LifecycleAutostart => "Launch at login",
        Message::LifecycleAutostartDescription => {
            "Register Meow Paw to start automatically when you sign in."
        }
        Message::LifecycleAutostartFailed => "Could not update launch-at-login setting.",
        Message::SettingsSaveFailed => "Could not save setting.",
        Message::LifecycleSilentStart => "Silent start",
        Message::LifecycleSilentStartDescription => {
            "Launch in the background without stealing window focus when the tray is active."
        }
        Message::LifecycleLightweightMode => "Lightweight mode",
        Message::LifecycleLightweightModeDescription => {
            "Reduce background UI polling when idle to conserve memory."
        }
        Message::LifecycleLogFiles => "Log files",
        Message::LifecycleLogFilesDescription => {
            "Export current session logs to disk or clear old log files."
        }
        Message::LifecycleExportLogs => "Export logs",
        Message::LifecycleClearLogs => "Clear logs",
        Message::LifecycleLogsExported => "Logs exported to config folder.",
        Message::LifecycleLogsCleared => "Saved log files cleared.",
        Message::NetAdvTitle => "Runtime network & service",
        Message::NetAdvDescription => {
            "Configure live /configs flags, proxy bypass/PAC, and inspect privileged TUN service readiness."
        }
        Message::NetAdvOpenDialog => "Configure",
        Message::NetAdvTabRuntime => "Core runtime",
        Message::NetAdvTabBypassPac => "Bypass & PAC",
        Message::NetAdvTabServiceTun => "Service & TUN",
        Message::NetAdvAllowLan => "Allow LAN",
        Message::NetAdvLiveReadOnly => {
            "The managed Meow does not support changing this while running."
        }
        Message::NetAdvIpv6 => "IPv6 routing",
        Message::NetAdvUnifiedDelay => "Unified delay",
        Message::NetAdvTcpConcurrent => "TCP concurrent",
        Message::NetAdvLogLevel => "Core log level",
        Message::NetAdvFindProcess => "Find process mode",
        Message::NetAdvBypassTitle => "System proxy bypass list (one entry per line)",
        Message::NetAdvProxyGuard => "System proxy guard",
        Message::NetAdvPacPreview => "Generated PAC script (loopback)",
        Message::NetAdvCopyPac => "Copy PAC",
        Message::NetAdvPacCopied => "PAC script copied.",
        Message::NetAdvServiceStatus => "Privileged service status",
        Message::NetAdvServiceRunning => "Running",
        Message::NetAdvServiceInstalled => "Installed (stopped)",
        Message::NetAdvServiceNotInstalled => "Not installed",
        Message::NetAdvServiceRecheck => "Re-check status",
        Message::NetAdvCopySystemdUnit => "Copy Linux systemd unit",
        Message::NetAdvUnitCopied => "systemd unit template copied.",
        Message::Home => "Home",
        Message::Proxies => "Proxies",
        Message::Profiles => "Profiles",
        Message::Connections => "Connections",
        Message::Rules => "Rules",
        Message::Logs => "Logs",
        Message::Unlock => "Route diagnostics",
        Message::Settings => "Settings",
        Message::SearchSettings => "Search settings",
        Message::NoMatchingSettings => "No matching settings",
        Message::Traffic => "Traffic",
        Message::TrafficActivity => "Traffic activity",
        Message::TrafficNoSamples => "No traffic samples available yet.",
        Message::SessionTotal => "Session total",
        Message::Upload => "Upload",
        Message::Download => "Download",
        Message::Memory => "Memory",
        Message::Stopping => "Stopping…",
        Message::ChooseEngine => "Choose engine",
        Message::ChooseProfile => "Choose profile",
        Message::ModeRule => "Rule",
        Message::ModeGlobal => "Global",
        Message::ModeDirect => "Direct",
        Message::ActiveProfile => "Active profile",
        Message::OverviewCurrentProfile => "Current profile",
        Message::OverviewAppliedProfile => "Applied profile",
        Message::OverviewAwaitingProfile => "Awaiting profile confirmation",
        Message::OverviewProxyChecking => "Checking",
        Message::OverviewProxyOff => "Not managed by Paw",
        Message::OverviewProxyOwned => "On for Paw",
        Message::OverviewProxyRecovery => "Recovery record present",
        Message::OverviewProxyUnknown => "Ownership unknown",
        Message::OverviewProxyError => "Error",
        Message::OverviewProxyReviewRecovery => "Review recovery",
        Message::OverviewProxyReviewError => "Review error",
        Message::OverviewStarting => "Starting…",
        Message::OverviewNeedsAttention => "Needs attention",
        Message::OverviewEngineError => "Meow reported an error",
        Message::OverviewEngineErrorHint => "Check the details before retrying.",
        Message::OverviewEngineErrorDetails => "Engine error details",
        Message::OverviewStopped => "Stopped",
        Message::OverviewNoListener => "No listener",
        Message::OverviewUnknownListener => "Listener status unconfirmed",
        Message::OverviewUnknownProfile => "Applied profile unconfirmed",
        Message::ListenerAddressCopied => "Local proxy address copied",
        Message::EnginePathCopied => "Engine path copied",
        Message::ProfilePathCopied => "Profile path copied",
        Message::EngineErrorCopied => "Engine error details copied",
        Message::OverviewNoRunningProfile => "No running profile",
        Message::OverviewUnconfirmedProfile => "Running profile unconfirmed",
        Message::OverviewNextProfile => "Next session",
        Message::OverviewRefreshSubscription => "Refresh subscription",
        Message::OverviewCurrentRoute => "Current route",
        Message::OverviewProxyMode => "Proxy mode",
        Message::OverviewProxyModeWaiting => "Available when Meow is ready.",
        Message::ProxyDesktopUnsupported => "Proxy mode controls are unavailable on this platform.",
        Message::OverviewProxyModeRule => "Route traffic according to the configuration rules.",
        Message::OverviewProxyModeGlobal => "Send traffic through the global proxy group.",
        Message::OverviewProxyModeDirect => "Connect without routing through proxy nodes.",
        Message::OverviewRouteUnavailable => "Route information unavailable",
        Message::OverviewRouteSelections => "Group selections · Rules may use different routes",
        Message::OverviewLocateRoute => "Locate selected node",
        Message::OverviewGlobalSelection => "Global group selection",
        Message::OverviewDirectRoute => "Direct mode",
        Message::Configuration => "Configuration",
        Message::ProxyGroups => "Proxy groups",
        Message::SelectedRoutes => "Selected routes",
        Message::Network => "Network",
        Message::MeowEngine => "Meow engine",
        Message::ManagedSession => "Managed session",
        Message::LocalListener => "Local listener",
        Message::SystemProxy => "System proxy",
        Message::ExistingSystemProxy => "Existing system proxy",
        Message::Copy => "Copy",
        Message::ShowDetails => "Show details",
        Message::HideDetails => "Hide details",
        Message::Filter => "Filter",
        Message::JumpToGroup => "Jump to group",
        Message::Providers => "Providers",
        Message::ManageProviders => "Manage providers",
        Message::ProxySearch => "Search proxy groups and nodes (Ctrl+F)",
        Message::ProxySearchClear => "Clear and close search",
        Message::ProxySearchClose => "Close search",
        Message::ProviderLastUpdate => "Last update",
        Message::ProviderQuota => "Quota",
        Message::ProviderQuotaUnknown => "Unknown",
        Message::ProviderTypeUnknown => "Unknown type",
        Message::ProviderEmpty => "No proxy providers in this inventory.",
        Message::ProviderDataStale => "Provider data may be stale. Refresh is disabled.",
        Message::ProviderDataUnavailable => "Provider data is unavailable. Refresh is disabled.",
        Message::ProviderReadRetrying => {
            "Could not read providers. This panel updates automatically when provider data is available again."
        }
        Message::ProviderCountUnavailable => "Node count unavailable",
        Message::NoCandidateRoutes => "This group has no candidate routes.",
        Message::SortDefault => "Sort: Default",
        Message::SortLatency => "Sort: Latency",
        Message::SortName => "Sort: Name",
        Message::Test => "Test",
        Message::Refresh => "Refresh",
        Message::MixedProxyPort => "Mixed proxy port",
        Message::SystemProxyHelp => {
            "Changes this account’s desktop HTTP/HTTPS proxy. Only apps that use desktop proxy settings are affected."
        }
        Message::SystemProxyChecking => "Checking desktop support…",
        Message::SystemProxyUnavailable => "Not supported in this desktop session.",
        Message::SystemProxyOff => {
            "Not enabled by Paw. Other desktop proxy settings may still be in use."
        }
        Message::SystemProxyOn => "On for this Paw session.",
        Message::SystemProxyActive => "On",
        Message::SystemProxyInactive => "Off",
        Message::SystemProxyRecovery => {
            "A recovery record is present. Paw will restore it only if the desktop settings still match."
        }
        Message::SystemProxyBlocked => "Could not confirm desktop proxy ownership.",
        Message::SystemProxyEnable => "Enable system proxy",
        Message::SystemProxyReviewEnable => "Enable…",
        Message::SystemProxyConsentPrompt => {
            "Paw will temporarily replace this account’s desktop proxy, including settings from other apps. When the settings still belong to Paw, disabling or stopping restores the previous values."
        }
        Message::SystemProxyConfirmEnable => "Enable for this session",
        Message::SystemProxyCancelEnable => "Cancel",
        Message::SystemProxyDisable => "Disable and restore",
        Message::SystemProxyRestore => "Restore previous settings",
        Message::SystemProxyRefresh => "Check again",

        Message::MixedProxyPortHelp => {
            "Listens on 127.0.0.1. Applies the next time you start the engine."
        }
        Message::MixedProxyPortCli => {
            "The launch flag overrides this saved port until you relaunch Paw."
        }
        Message::MixedProxyPortSave => "Save port",
        Message::MixedProxyPortSaved => "Port saved. The active session is unchanged.",
        Message::MixedProxyPortConflictHelp => {
            "Choose another port in Settings. Paw will not stop the service using this port."
        }
        Message::MixedProxyPortOpenSettings => "Change local proxy port",
        Message::EngineSession => "Managed engine",
        Message::MixedProxyPortInvalid => "Enter a port from 1 to 65535.",
        Message::MixedProxyPortSaveFailed => "Could not save the mixed proxy port.",
        Message::Theme => "Appearance",
        Message::ThemeLight => "Light",
        Message::ThemeDark => "Dark",
        Message::ThemePreviewOverride => {
            "Dark appearance is active for this launch (--dark-preview)."
        }
        Message::ThemeSaveFailed => "Could not save the appearance preference.",
        Message::ReduceMotion => "Reduce motion",
        Message::ReduceMotionDescription => "Reduce interface animations. Applies immediately.",
        Message::ReduceMotionSaveFailed => "Could not save the motion preference.",
        Message::ProviderNoUsage => "No usage information",
        Message::ProviderAwaitingUpdate => "Awaiting first update",
        Message::ProviderRefreshing => "Refreshing…",
        Message::ProviderRefreshAll => "Refresh all HTTP providers",
        Message::ProviderRefreshBatchLimit => "More than 32 HTTP providers. Refresh individually.",
        Message::ProviderRefreshProgress => "Refresh results",
        Message::ProviderRefreshSucceeded => "Refreshed",
        Message::ProviderRefreshFailed => "Failed",
        Message::ProviderRefreshUnknown => "Result unknown",
        Message::ProviderRefreshNotAttempted => "Not attempted",
        Message::ProviderRefreshRestartRequired => {
            "The last refresh may still be running. Quit and reopen Paw, then apply a profile before refreshing again."
        }
        Message::ProviderRefreshBusy => "Another provider is refreshing",
        Message::ProviderRefreshUnavailable => "Refresh unavailable",
        Message::LatencyTestDescription => {
            "Latency test · Meow opens this HTTPS URL through the chosen proxy."
        }
        Message::NoMatchingGroups => "No matching groups",
        Message::TryAnotherRoute => "Try another route or group name.",
        Message::NoProxyGroups => "No proxy groups yet",
        Message::StartToViewGroups => "Apply a profile in Profiles to view its groups.",
        Message::ProxyRoutesWaiting => "Waiting for proxy groups",
        Message::ProxyRoutesWaitingDetail => {
            "The controller has not provided the current routes yet."
        }
        Message::ProxyRoutesRetry => {
            "The controller did not return routes. Paw will retry automatically."
        }
        Message::Route => "route",
        Message::Routes => "routes",
        Message::Groups => "groups",
        Message::Node => "node",
        Message::Nodes => "nodes",
        Message::System => "System",
        Message::SystemProxyDescription => {
            "Paw only changes the desktop proxy when you explicitly enable it."
        }
        Message::TunMode => "TUN mode",
        Message::TunDescription => "A virtual network interface is not available in this build.",
        Message::ListenerDescription => "Only apps configured to use Paw are routed through it.",
        Message::Unmanaged => "Unmanaged",
        Message::Unavailable => "Unavailable",
        Message::Loopback => "Local only",
        Message::KeepRunning => "Keep running",
        Message::NoExecutableSelected => "No executable selected",
        Message::UnlockApplyProfile => "Apply a profile in Profiles to check routes.",
        Message::UnlockChooseGroup => "Run checks for a proxy group",
        Message::UnlockGroup => "Proxy group",
        Message::UnlockCancel => "Cancel checks",
        Message::UnlockChecking => "Checking routes…",
        Message::UnlockCancelling => "Waiting for the current check to finish…",
        Message::UnlockUnsupportedCore => "Route-pinned checks require a compatible Meow core.",
        Message::UnlockNoRoutes => "Choose a proxy group with eligible routes.",
        Message::UnlockComplete => "Checks complete",
        Message::UnlockRankDetail => {
            "Ranked by checks passed, then lowest total latency for those checks."
        }
        Message::UnlockCancelled => "Cancelled",
        Message::UnlockUnavailableDetail => "Could not run checks through the managed core.",
        Message::UnlockPlatformUnavailable => "Managed route checks require Linux or Windows.",
        Message::UnlockPending => "Pending",
        Message::UnlockNotRun => "Not run",
        Message::UnlockPassed => "Passed",
        Message::UnlockTimedOut => "Timed out",
        Message::UnlockCheckFailed => "Check failed",
        Message::MeowExecutable => "Meow executable",
        Message::Browse => "Browse…",
        Message::HideFullPath => "Hide full path",
        Message::ShowFullPath => "Show full path",
        Message::CopyPath => "Copy path",
        Message::Language => "Language",
        Message::SettingsReadOnly => "Read-only status",
        Message::EngineLocked => "Locked",
        Message::SavedLanguage => "Saved choice",
        Message::CurrentLanguage => "Current launch language",
        Message::LanguageSystem => "System",
        Message::LanguageRestart => {
            "Restart Paw to apply a saved change. A launch override takes precedence."
        }
        Message::LanguageUnavailable => {
            "Language selection is unavailable because preferences are not persistent."
        }
        Message::LanguageSaveFailed => {
            "Could not save the language choice. The saved choice has not changed."
        }
        Message::TrayBehavior => "Tray behavior",
        Message::TrayDescription => {
            "Closing the window keeps Paw running when a desktop tray is available."
        }
        Message::TrayDisabled => "Tray disabled",
        Message::TrayUnavailable => "Tray unavailable",
        Message::TrayQuitDescription => {
            "Closing the window requests Quit instead of hiding to the tray."
        }
        Message::ApplicationVersion => "Application version",
        Message::QuitApplication => "Quit application",
        Message::QuitDescription => "Quitting also stops the managed engine.",
        Message::QuitPaw => "Quit Meow Paw",
        Message::NoProfileSelected => "No profile selected",
        Message::Subscription => "Subscription",
        Message::ImportYamlCopies => "Import YAML copies",
        Message::DropYamlCopies => {
            "Drop YAML files here to import copies without switching profiles."
        }
        Message::AttachLocalYaml => "Use existing file",
        Message::ImportingYamlCopies => "Importing YAML copies…",
        Message::PickYamlCopies => "Choose YAML files to import",
        Message::LocalYamlImportFailed => {
            "Could not save the imported profiles. No profiles were added."
        }
        Message::LocalYamlPickerFailed => "Could not open the YAML file picker.",
        Message::ImportLocalYaml => "Import local YAML",
        Message::AddSubscription => "Add HTTPS subscription",
        Message::SubscriptionUrl => "HTTPS subscription URL",
        Message::ProfileImport => "Import",
        Message::ProfileNew => "New",
        Message::ProfileNewLocal => "Create local profile",
        Message::ProfileNewName => "File name",
        Message::ProfileCreate => "Create",
        Message::ProfileCreateInvalid => "Enter a valid file name and YAML profile.",
        Message::ImportSubscription => "Import subscription",
        Message::CancelSubscription => "Cancel",
        Message::RenameSubscription => "Rename",
        Message::RemoveSubscription => "Remove subscription",
        Message::DetachSubscription => "Forget profile reference",
        Message::SubscriptionDetached => {
            "The profile reference was forgotten. You can now remove the subscription."
        }
        Message::ConfirmRemoveSubscription => "Remove local subscription",
        Message::RemoveSubscriptionDetail => {
            "Remove this saved subscription and its downloaded copy from Paw? Nothing will be sent to the provider. This cannot be undone."
        }
        Message::SubscriptionRemoveBlocked => {
            "Stop the engine, select another profile, and forget this profile reference before removing the subscription."
        }
        Message::SubscriptionRemoveFailed => {
            "Could not remove the saved subscription. It has been retained where possible."
        }
        Message::SubscriptionRemoved => "The saved subscription was removed from Paw.",
        Message::SubscriptionName => "Local name, up to 80 characters (blank uses the ID)",
        Message::SubscriptionNameTooLong => "Enter a name of 80 characters or fewer.",
        Message::SaveSubscriptionName => "Save",
        Message::SavingSubscriptionName => "Saving name…",
        Message::SubscriptionNameSaveFailed => "Could not save the subscription name",
        Message::DownloadingSubscription => "Downloading subscription…",
        Message::LiveApplyWarning => {
            "Apply live and Reload keep Meow running, but can disconnect active connections."
        }
        Message::NoLocalProfiles => "No local profiles",
        Message::ProfileNameFilter => "Filter profile names",
        Message::NoMatchingProfiles => "No matching profiles",
        Message::ProfileFilterDetail => "Try another profile name.",
        Message::ImportYamlDetail => {
            "Import a YAML file. Paw prepares a separate session copy and leaves your file unchanged."
        }
        Message::SubscriptionManualOnly => "Manual refresh only",
        Message::SubscriptionAutoEnabled => "Automatic refresh on · saves only",
        Message::SubscriptionEnableAuto => "Enable automatic refresh",
        Message::SubscriptionDisableAuto => "Disable automatic refresh",
        Message::SubscriptionSavingAuto => "Saving refresh preference…",
        Message::SubscriptionAutoSaved => "Automatic refresh preference saved.",
        Message::SubscriptionAutoSaveFailed => "Could not save the automatic refresh preference.",
        Message::SubscriptionAutoRefreshed => {
            "Automatic subscription update saved. Running settings are unchanged."
        }
        Message::SubscriptionAutoRefreshFailed => {
            "Automatic refresh could not update one subscription."
        }
        Message::SubscriptionLocalInterval => "Local override",
        Message::SubscriptionProviderInterval => "Provider suggests",
        Message::SubscriptionDetail => "HTTPS subscription",
        Message::LocalProfileSource => "Local YAML file",
        Message::EditLocalProfile => "Edit imported YAML",
        Message::EditLocalProfileWarning => {
            "Only this imported copy is edited. The original file and running settings are unchanged. The editor may show private values."
        }
        Message::EditLocalProfileOpenFailed => "Could not open this imported YAML copy.",
        Message::EditLocalProfileLoading => "Opening imported YAML…",
        Message::EditLocalProfileValidate => "Validate YAML",
        Message::EditLocalProfileValid => "YAML passed Paw validation. Nothing has been saved.",
        Message::EditLocalProfileInvalid => {
            "This YAML is invalid or uses settings Paw cannot manage."
        }
        Message::EditLocalProfileConflict => {
            "The file changed after you opened it. Close and reopen it before overwriting anything."
        }
        Message::EditLocalProfileSave => "Save copy",
        Message::EditLocalProfileSaving => "Checking imported YAML…",
        Message::EditLocalProfileSaved => {
            "Imported YAML saved. Reload the profile to use the changes."
        }
        Message::EditLocalProfileSaveFailed => "The imported YAML could not be saved.",
        Message::EditLocalProfileClose => "Close editor",
        Message::RuntimeSettings => "Runtime settings",
        Message::ShowRuntimeSettings => "View runtime settings",
        Message::HideRuntimeSettings => "Hide runtime settings",
        Message::RuntimeSettingsPrivate => {
            "Read-only summary. Profile contents and credentials are not shown."
        }
        Message::RuntimeRoutingMode => "Routing mode",
        Message::RuntimeTunDisabled => "Off in managed sessions",
        Message::Running => "Running",
        Message::NextSession => "Next session",
        Message::Applying => "Applying…",
        Message::Reload => "Reload",
        Message::ProfileApplyNeedsEngine => "Choose a Meow executable in Settings before applying.",
        Message::ApplyProfile => "Apply",
        Message::ApplyLive => "Apply live",
        Message::Use => "Use",
        Message::UseOnNextStart => "Use on next start",
        Message::ShowProfilePath => "Show path",
        Message::HideProfilePath => "Hide path",
        Message::CopyProfilePath => "Copy path",
        Message::Forget => "Forget",
        Message::LastStartDiagnostics => "Diagnostics from the last start attempt",
        Message::ChooseYaml => "Choose Meow YAML",
        Message::FilePickerNoLocalFile => "No local file selected. Choose a file on this device.",
        Message::FilePickerCancelWait => "Cancel waiting",
        Message::FilePickerWaiting => "Waiting for the system file picker…",
        Message::ChooseMeowExecutable => "Choose Meow executable",
        Message::FilePickerFailed => {
            "Could not open the file picker. Check your system file chooser and try again."
        }
        Message::ListSubscriptionsFailed => "Could not list saved subscriptions.",
        Message::SubscriptionSaved => "Subscription saved. Select Use or Apply live when ready.",
        Message::SubscriptionImportStarting => "Subscription saved. Starting Meow…",
        Message::SubscriptionImportRunning => "Subscription saved and running.",
        Message::SubscriptionImportNotRunning => {
            "Subscription saved, but Meow did not start. Apply it from Profiles when ready."
        }
        Message::SubscriptionRefreshed => "Subscription refreshed and saved.",
        Message::RefreshSubscriptions => "Refresh subscriptions",
        Message::SubscriptionBatchTitle => "Subscription refresh results",
        Message::SubscriptionBatchSaveOnly => {
            "Changes are saved only. Reload the active subscription to use its update."
        }
        Message::SubscriptionBatchCancel => "Stop after current subscription",
        Message::SubscriptionBatchStopping => "Stopping after current subscription…",
        Message::SubscriptionBatchDismiss => "Dismiss results",
        Message::SubscriptionBatchNotStarted => "Not started",
        Message::SubscriptionBatchQueued => "Waiting to refresh",
        Message::ApplyingRefreshedSubscription => "Subscription saved. Applying to Meow…",
        Message::SubscriptionRefreshedAndApplied => "Subscription refreshed and applied.",
        Message::SubscriptionRefreshedNotApplied => {
            "Subscription saved, but not applied. Apply it from Profiles when ready."
        }
        Message::SubscriptionRefreshedUnconfirmed => {
            "Subscription saved, but Meow did not confirm that it was applied."
        }
        Message::ChooseExistingYaml => "Choose an existing local YAML file.",
        Message::InvalidSubscriptionUrl => {
            "Enter an HTTPS subscription URL without user info or a fragment."
        }
        Message::SubscriptionDownloadFailed => "Could not download the subscription",
        Message::SubscriptionTooLarge => "Subscription profile exceeds the size limit",
        Message::SubscriptionInvalidText => "Subscription did not return UTF-8 text",
        Message::SubscriptionInvalidProfile => "Subscription profile is invalid",
        Message::SubscriptionNoProxies => "Subscription has no proxies or proxy providers",
        Message::SubscriptionSaveFailed => "Could not save the subscription",
        Message::SubscriptionReadFailed => "Could not read the saved subscription",
        Message::CheckSavedSubscription => "Check saved copy",
        Message::CheckingSavedSubscription => "Checking saved subscription",
        Message::SavedSubscriptionReadable => "Saved subscription is readable",
        Message::SubscriptionRefreshSaveFailed => "Could not save the refreshed subscription",
        Message::SubscriptionWriteConflict => {
            "Subscription is busy or has changed. Please try again."
        }
        Message::ActiveConnections => "active",
        Message::ActiveTab => "Active",
        Message::ClosedTab => "Closed",
        Message::NoClosedConnections => "No closed connections recorded",
        Message::NoClosedConnectionsDetail => {
            "Connections observed closing in this session appear here."
        }
        Message::LiveConnectionsUnavailable => "Live connections unavailable",
        Message::LiveConnectionsUnavailableDetail => "Waiting for a live connection sample.",
        Message::NoActiveConnections => "No active connections",
        Message::ListenerConnectionsDetail => "Traffic handled by the Paw listener appears here.",
        Message::NoMatchingConnections => "No matching connections",
        Message::ConnectionFilterDetail => {
            "Change or clear the filter. Search destination, policy chain, matched rule, transport, or process when available."
        }
        Message::SortAscending => "Ascending",
        Message::SortDescending => "Descending",
        Message::ConnectionSortOriginal => "Sort: Original order",
        Message::ConnectionSortDestination => "Sort: Destination",
        Message::ConnectionSortTotalData => "Sort: Most data",
        Message::ConnectionSortLiveRate => "Sort: Live rate",
        Message::StartToViewConnections => {
            "Apply a profile in Profiles to monitor its live connections."
        }
        Message::DestinationColumn => "DESTINATION",
        Message::ConnectionTransfersColumn => "TRANSFERRED",
        Message::RouteColumn => "ROUTE",
        Message::RuleColumn => "RULE",
        Message::CloseConnection => "Close",
        Message::CloseConnectionAction => "Close connection",
        Message::CloseMatchingReview => "Close matching…",
        Message::CloseMatchingConfirm => "Close reviewed connections",
        Message::CloseMatchingPending => "Closing reviewed connections…",
        Message::CloseMatchingUnavailable => "Matching close unavailable",
        Message::CloseMatchingCancel => "Cancel",
        Message::CloseMatchingScope => {
            "Only these active connections are included. New or unmatched connections will not be closed."
        }

        Message::ConnectionDetails => "Details",
        Message::CloseDetails => "Close details",
        Message::Transport => "Transport",
        Message::UnknownValue => "Unknown",
        Message::CurrentSampleTotals => "Last reported totals · Active sample",
        Message::ClosedSampleTotals => "Last reported totals · Last sample before closure",

        Message::RuleSets => "Rule sets",
        Message::ReadRuleSets => "Read rule sets",
        Message::ReadingRuleSets => "Reading rule sets…",
        Message::RuleSetRefreshScope => {
            "Refresh a remote (HTTP) or local file rule set without reloading the profile. Inline rule sets cannot be refreshed."
        }
        Message::RuleSetsNotLoaded => "Rule sets have not been loaded.",
        Message::RuleSetsEmpty => "No rule sets found.",
        Message::RuleSetsUnavailable => "Could not read rule sets from the controller.",
        Message::RuleSetSource => "Source",
        Message::RuleSetCount => "Rules",
        Message::RuleSetUpdated => "Updated",
        Message::RuleSetRedacted => "[hidden]",
        Message::RefreshRules => "Refresh rules",
        Message::RuleLineColumn => "LINE",
        Message::RulePayloadFilter => "Search payload",
        Message::NoMatchingRules => "No matching rules",
        Message::EmptyRuleSnapshot => "No rules reported",
        Message::EmptyRuleSnapshotDetail => "The active engine returned an empty rule list.",
        Message::TelemetryTransitionDetail => "This view updates when the engine is ready.",
        Message::RuleFilterDetail => "Change or clear the payload search.",
        Message::PreviousRulesPage => "Previous",
        Message::NextRulesPage => "Next",
        Message::RuleTypeColumn => "TYPE",
        Message::RuleMatchColumn => "MATCH",
        Message::RulePolicyColumn => "POLICY",
        Message::NoRuleSnapshot => "No rule snapshot",
        Message::RefreshRulesDetail => "Refresh to read the live rules from Meow.",
        Message::NoRunningSession => "No running session",
        Message::StartToViewRules => {
            "Apply a profile in Profiles to inspect its rules and routing policies."
        }
        Message::LogLevelAll => "All levels",
        Message::LogLevelDebug => "Debug",
        Message::LogLevelInfo => "Info",
        Message::LogLevelWarn => "Warning",
        Message::LogLevelError => "Error",
        Message::NoMatchingLogs => "No matching log entries",
        Message::LogFilterDetail => "Try a different search or level.",
        Message::ClearLogs => "Clear",
        Message::ClearLiveLogs => "Clear live logs",
        Message::PauseLogs => "Pause view",
        Message::ResumeLogs => "Resume",
        Message::LogNewestFirst => "Order: Newest first",
        Message::LogOldestFirst => "Order: Oldest first",
        Message::LogsPausedCaption => "View paused · Live logs continue; resume to catch up.",
        Message::PausedLogsEmpty => "No entries when paused",
        Message::PausedLogsEmptyDetail => "Resume to see current log entries.",
        Message::WaitingForLogs => "Waiting for log entries",
        Message::WaitingForLogsDetail => "New messages from this Meow session appear here.",
        Message::StartToViewLogs => {
            "Apply a profile in Profiles to view live Meow logs. Entries are kept only for the current session."
        }
    }
}

fn chinese(key: Message) -> &'static str {
    match key {
        Message::AppTitle => "Meow Paw",
        Message::NavigationMenu => "导航选项",
        Message::CollapseNavigation => "折叠侧栏",
        Message::AutomaticNavigationWidth => "自动调整侧栏宽度",
        Message::MovePageUp => "上移页面",
        Message::MovePageDown => "下移页面",
        Message::RestoreNavigationOrder => "恢复默认页面顺序",
        Message::NavigationSaveFailed => "无法保存导航偏好。",
        Message::BackToTop => "回到顶部",
        Message::SearchOptions => "搜索选项",
        Message::SearchMatchCase => "区分大小写",
        Message::SearchWholeWords => "全词匹配",
        Message::SearchRegex => "正则表达式",
        Message::SearchInvalidRegex => "正则表达式无效",
        Message::ClearSearch => "清除搜索",
        Message::HomeCustomizeCards => "自定义卡片",
        Message::HomeCardsReset => "恢复全部显示",
        Message::ConnectionsColumnsReset => "重置列设置",
        Message::HomeCardsSaveFailed => "无法保存首页卡片偏好。",
        Message::HomeEngineInfo => "内核信息",
        Message::HomeSystemInfo => "系统信息",
        Message::HomeCoreVersion => "内核版本",
        Message::HomeUptime => "运行时长",
        Message::HomeRulesCount => "规则数量",
        Message::HomeRestartEngine => "重启内核",
        Message::HomeRestartRequested => "正在重启 Meow 内核…",
        Message::HomeRestartFailed => "无法重启 Meow 内核。",
        Message::HomeOperatingSystem => "操作系统",
        Message::HomeRunningMode => "运行模式",
        Message::HomeManagedSidecar => "托管内核",
        Message::HomeSelectGroup => "代理组",
        Message::HomeSelectNode => "节点",
        Message::HomeTestActiveNode => "测速",
        Message::HomeRouteSwitchFailed => "无法切换当前节点。",
        Message::HomeRouteProbeFailed => "无法发起延迟测试。",
        Message::HomeRouteSortDefault => "排序：默认",
        Message::HomeRouteSortDelay => "排序：延迟",
        Message::HomeRouteSortName => "排序：名称",
        Message::HomeTrafficRange1m => "1 分钟",
        Message::HomeTrafficRange5m => "5 分钟",
        Message::HomeTrafficRange10m => "10 分钟",
        Message::HomeActiveConnections => "连接数",
        Message::HomeAllCardsHidden => "所有首页卡片均已隐藏",
        Message::HomeAllCardsHiddenDetail => "点击顶栏的“自定义卡片”重新显示需要的面板。",
        Message::LocalFile => "本地文件",
        Message::ProxyColumns => "列数",
        Message::ProxyColumnsAuto => "自动",
        Message::ProxyPinned => "已固定",
        Message::ProxyUnfix => "解除固定",
        Message::ProxyUnfixFailed => "无法解除节点固定。",
        Message::ProxyFilterPlaceholder => "筛选节点（如 delay<200、type=vmess）",
        Message::OpenProfiles => "打开配置页",
        Message::OpenLogs => "打开日志",
        Message::ProfileSaved => "已保存",
        Message::ProfileMoreActions => "更多操作",
        Message::ProfileEnhanceTools => "增强配置",
        Message::ProfileOpenWebsite => "打开官网",
        Message::ProfileMoveUp => "前移",
        Message::ProfileMoveDown => "后移",
        Message::ProfileSelectMode => "多选",
        Message::ProfileSelectDone => "完成",
        Message::ProfileSelectAll => "全选",
        Message::ProfileUpdateSelected => "更新已选",
        Message::ProfileDeleteSelected => "删除已选",
        Message::ProfileDeleteSelectedConfirm => {
            "删除所选的非运行中配置？正在运行或切换中的配置将被保留。"
        }
        Message::ProfileUpdateViaProxy => "经代理更新",
        Message::ProfilePasteUrl => "粘贴",
        Message::RuntimePreviewModal => "脱敏预览",
        Message::RuntimeActiveProfile => "运行中配置",
        Message::RuntimeGroupsCount => "代理组数",
        Message::RuntimeNodesCount => "节点数",
        Message::RuntimeRedactedNote => "已省略订阅链接、密钥与节点凭据等敏感字段。",
        Message::ConnectionsViewList => "列表",
        Message::ConnectionsViewTable => "表格",
        Message::ConnectionsColumns => "列管理",
        Message::ConnectionsCloseAll => "关闭全部",
        Message::ConnectionsCloseAllConfirm => "确定关闭全部活动连接？",
        Message::ConnectionsClearClosed => "清空已关闭",
        Message::ConnectionColHost => "主机",
        Message::ConnectionColProcess => "进程",
        Message::ConnectionColDlSpeed => "下载速率",
        Message::ConnectionColUlSpeed => "上传速率",
        Message::ConnectionColSource => "来源",
        Message::ConnectionColDestination => "目标地址",
        Message::ConnectionColType => "类型",
        Message::ConnectionColStart => "开始时间",
        Message::ConnectionFieldSniffHost => "嗅探域名",
        Message::ConnectionFieldProcessPath => "进程路径",
        Message::ConnectionFieldRulePayload => "规则内容",
        Message::ConnectionFieldDnsMode => "DNS 模式",
        Message::ConnectionFieldRemoteDestination => "远端地址",
        Message::RuleRefreshAll => "全部更新",
        Message::LogCopied => "已复制日志。",
        Message::CopyLogLine => "复制本条日志",
        Message::CopyFilteredLogs => "复制筛选后的日志",
        Message::LogJumpToLatest => "跳到最新",
        Message::SettingsBasic => "基础",
        Message::SettingsAdvanced => "进阶",
        Message::CopyProxyEnv => "复制代理环境变量",
        Message::ProxyEnvironment => "代理环境变量",
        Message::SettingsDns => "DNS 覆盖",
        Message::SettingsDnsHint => {
            "输入 YAML 格式的 DNS 设置，例如 enable 或 nameserver。单个配置的覆盖项优先。"
        }
        Message::CopyProxyEnvDescription => "复制本地混合代理的终端环境变量命令。",
        Message::ProxyEnvCopied => "已复制代理环境变量命令。",
        Message::OpenConfigDir => "打开配置目录",
        Message::OpenConfigDirDescription => "在文件管理器中查看 Paw 偏好设置与已保存订阅。",
        Message::ConfigDirOpened => "已打开配置目录。",
        Message::ConfigDirUnavailable => "当前会话未启用配置目录。",
        Message::ConfigDirOpenFailed => "无法打开配置目录。",
        Message::DefaultStartPage => "默认启动页",
        Message::DefaultStartPageDescription => "未指定 --page 时启动 Paw 默认打开的页面。",
        Message::DefaultProbeUrl => "默认测速参数",
        Message::DefaultProbeUrlDescription => "节点延迟测试默认使用的 HTTPS 地址和超时毫秒数。",
        Message::DefaultProbeTimeout => "超时 (ms)",
        Message::DefaultProbeSave => "保存",
        Message::DefaultProbeSaved => "已保存默认测速参数。",
        Message::DefaultProbeInvalid => "请输入有效的 https:// 地址和 500–15000 毫秒超时。",
        Message::SidebarLayout => "紧凑侧栏",
        Message::SidebarLayoutDescription => "将左侧导航栏保持为仅图标折叠模式。",
        Message::LanguageLiveApplied => "切换后立即同步窗口与系统托盘菜单。",
        Message::SettingsJumpResults => "匹配的设置项",
        Message::SettingsJumpHint => "支持 ↑/↓ 选择并按 Enter 直达设置字段。",
        Message::UnlockTabMedia => "流媒体与 AI 解锁",
        Message::UnlockTabRoutes => "节点 204 诊断",
        Message::UnlockMediaDescription => "通过当前运行中的本地代理检测服务可用性与出口地区。",
        Message::UnlockCheckAll => "全部检测",
        Message::UnlockClearResults => "清空结果",
        Message::UnlockRetry => "重试",
        Message::UnlockRetest => "重测当前组",
        Message::UnlockStatusUnlocked => "已解锁",
        Message::UnlockStatusOriginalsOnly => "仅自制剧",
        Message::UnlockStatusUnverified => "未能验证",
        Message::UnlockStatusBlocked => "不可用",
        Message::UnlockStatusChecking => "检测中",
        Message::UnlockRegion => "地区",
        Message::UnlockCategoryStreaming => "流媒体",
        Message::UnlockCategoryAi => "AI",
        Message::UnlockCategoryPlatform => "平台",
        Message::HomeSiteTest => "网站测速",
        Message::HomeSiteTestAll => "全部测速",
        Message::HomeSitesEdit => "编辑网站",
        Message::HomeSiteRemove => "移除网站",
        Message::HomeSitesInvalid => "请填写网站名称和不重复的 HTTPS 地址，最多可添加 64 项。",
        Message::HomeSitesAdd => "添加网站",
        Message::HomeSiteName => "网站名称",
        Message::HomeTrafficStyle => "平滑曲线",
        Message::HomeTotalUpload => "总上传",
        Message::HomeTotalDownload => "总下载",
        Message::HomeSiteTestIdle => "点击测试",
        Message::HomeIpInfo => "出口 IP",
        Message::HomeIpDetect => "检测 IP",
        Message::HomeIpDetecting => "检测中…",
        Message::HomeIpFailed => "查询失败",
        Message::HomeIpReveal => "显示 IP",
        Message::HomeIpHide => "隐藏 IP",
        Message::HomeIpCopied => "出口 IP 已复制",
        Message::HomeIpLocation => "地区",
        Message::HomeIpAsn => "运营商 / ASN",
        Message::HomeIpNeedEngine => "启动内核后可通过本地代理执行网络检测。",
        Message::EnhanceGlobalMerge => "全局合并",
        Message::EnhanceProfileMerge => "单配置合并 YAML",
        Message::EnhanceRulesEditor => "规则编辑器",
        Message::EnhanceValidatePreview => "校验并预览",
        Message::EnhanceSave => "保存",
        Message::EnhanceSaveAndApply => "保存并应用",
        Message::EnhanceSaved => "增强配置已保存。",
        Message::EnhanceSaveFailed => "保存增强配置失败。",
        Message::EnhanceBadgeEnhanced => "已增强",
        Message::EnhanceBadgeOriginal => "原始配置",
        Message::EnhanceMergeHint => {
            "支持 YAML 深度合并以及 prepend-rules、append-rules、prepend-proxies、append-proxies。"
        }
        Message::EnhanceRulePayloadPlaceholder => "域名、IP 段、进程名…",
        Message::EnhanceRuleAdd => "添加规则",
        Message::EnhanceRulePrepend => "前置插入",
        Message::EnhanceRuleAppend => "置于 MATCH 前",
        Message::EnhanceRuleNoResolve => "不解析域名",
        Message::EnhanceRuleEmpty => "暂无自定义规则。",
        Message::EnhanceLogTitle => "增强日志",
        Message::EnhancePreviewTitle => "脱敏增强配置预览",
        Message::EnhanceAddRuleFromConn => "+ 规则",
        Message::EnhanceConnRuleTitle => "从连接生成规则",
        Message::EnhanceProxiesGroupsEditor => "节点与策略组",
        Message::EnhanceTabCustomProxies => "自定义节点",
        Message::EnhanceTabCustomGroups => "自定义策略组",
        Message::EnhanceProxyNamePlaceholder => "节点名称（例如 ExitUS）",
        Message::EnhanceProxyYamlPlaceholder => "type: socks5\nserver: 127.0.0.1\nport: 1080",
        Message::EnhanceAddProxy => "添加节点",
        Message::EnhanceGroupNamePlaceholder => "策略组名称（例如 流媒体）",
        Message::EnhanceGroupMembersPlaceholder => "用逗号分隔节点或策略组名称",
        Message::EnhanceAddGroup => "添加策略组",
        Message::EnhanceProxyChain => "代理链",
        Message::EnhanceProxyChainHint => {
            "按入口 → 中转 → 出口顺序选择至少 2 个节点，自动串联 dialer-proxy 并生成 Proxy Chain 组。"
        }
        Message::EnhanceProxyChainEnable => "启用代理链",
        Message::EnhanceProxyChainUndo => "撤销并清空",
        Message::EnhanceProxyChainEmpty => "尚未选择节点，请从下方点击添加。",
        Message::EnhanceProxyChainAvailable => "当前运行配置中的可用节点",
        Message::EnhanceScriptEditor => "脚本变换",
        Message::EnhanceScriptHint => {
            "沙箱变换指令（无文件/网络权限）：set <路径> = <json>、delete <路径>、prepend_rule <规则>、append_rule <规则>、remove_rule <关键词>、rename_proxy <旧> => <新>、drop_proxy <关键词>、set_dialer <节点> = <前置>。"
        }
        Message::BackupAndRestore => "备份与恢复",
        Message::BackupAndRestoreDescription => "创建本地配置快照，或通过 HTTPS WebDAV 同步备份。",
        Message::BackupOpenDialog => "管理备份",
        Message::BackupCreateLocal => "立即备份",
        Message::BackupCreated => "已创建本地备份。",
        Message::BackupFailed => "备份操作失败。",
        Message::BackupRestore => "恢复",
        Message::BackupRestored => "备份已恢复，重启 Paw 后完全生效。",
        Message::BackupHistoryTitle => "本地备份历史",
        Message::BackupHistoryEmpty => "暂无本地备份记录。",
        Message::BackupWebDavTitle => "WebDAV 同步（仅限 HTTPS）",
        Message::BackupWebDavUrlPlaceholder => "https://dav.example.com/paw/",
        Message::BackupWebDavUserPlaceholder => "用户名",
        Message::BackupWebDavPassPlaceholder => "密码（仅本次操作使用，不写入日志）",
        Message::BackupWebDavTest => "测试连接",
        Message::BackupWebDavUpload => "上传备份",
        Message::BackupWebDavSuccess => "WebDAV 操作成功。",
        Message::LifecycleAutostart => "开机自启",
        Message::LifecycleAutostartDescription => "登录系统时自动启动 Meow Paw。",
        Message::LifecycleAutostartFailed => "未能更新开机自启设置。",
        Message::SettingsSaveFailed => "未能保存设置。",
        Message::LifecycleSilentStart => "静默启动",
        Message::LifecycleSilentStartDescription => "系统托盘可用时静默后台启动，不抢占窗口焦点。",
        Message::LifecycleLightweightMode => "轻量模式",
        Message::LifecycleLightweightModeDescription => "空闲时降低界面轮询频率以节省内存。",
        Message::LifecycleLogFiles => "日志文件管理",
        Message::LifecycleLogFilesDescription => "导出当前会话日志到配置目录或清理历史日志文件。",
        Message::LifecycleExportLogs => "导出日志",
        Message::LifecycleClearLogs => "清理日志",
        Message::LifecycleLogsExported => "日志已导出至配置目录。",
        Message::LifecycleLogsCleared => "已清理保存的日志文件。",
        Message::NetAdvTitle => "高级网络与特权服务",
        Message::NetAdvDescription => {
            "配置内核实时 /configs 参数、系统代理绕过列表/PAC 及特权服务与 TUN 状态检测。"
        }
        Message::NetAdvOpenDialog => "高级配置",
        Message::NetAdvTabRuntime => "内核运行时",
        Message::NetAdvTabBypassPac => "绕过与 PAC",
        Message::NetAdvTabServiceTun => "特权服务与 TUN",
        Message::NetAdvAllowLan => "允许局域网连接",
        Message::NetAdvLiveReadOnly => "托管的 Meow 不支持在运行时修改此项。",
        Message::NetAdvIpv6 => "启用 IPv6",
        Message::NetAdvUnifiedDelay => "统一延迟",
        Message::NetAdvTcpConcurrent => "TCP 并发",
        Message::NetAdvLogLevel => "内核日志级别",
        Message::NetAdvFindProcess => "进程匹配模式",
        Message::NetAdvBypassTitle => "系统代理绕过列表（每行一项）",
        Message::NetAdvProxyGuard => "系统代理守护",
        Message::NetAdvPacPreview => "生成的本地回环 PAC 脚本",
        Message::NetAdvCopyPac => "复制 PAC",
        Message::NetAdvPacCopied => "PAC 脚本已复制。",
        Message::NetAdvServiceStatus => "特权服务状态",
        Message::NetAdvServiceRunning => "运行中",
        Message::NetAdvServiceInstalled => "已安装（未运行）",
        Message::NetAdvServiceNotInstalled => "未安装",
        Message::NetAdvServiceRecheck => "重新检测",
        Message::NetAdvCopySystemdUnit => "复制 Linux systemd 单元",
        Message::NetAdvUnitCopied => "systemd 服务单元模板已复制。",
        Message::Home => "首页",
        Message::Proxies => "代理",
        Message::Profiles => "配置",
        Message::Connections => "连接",
        Message::Rules => "规则",
        Message::Logs => "日志",
        Message::Unlock => "线路检测",
        Message::Settings => "设置",
        Message::SearchSettings => "搜索设置",
        Message::NoMatchingSettings => "没有匹配的设置",
        Message::Traffic => "流量",
        Message::TrafficActivity => "流量趋势",
        Message::TrafficNoSamples => "暂无流量采样数据。",
        Message::SessionTotal => "会话总流量",
        Message::Upload => "上传",
        Message::Download => "下载",
        Message::Memory => "内存",
        Message::Stopping => "正在停止…",
        Message::ChooseEngine => "选择引擎",
        Message::ChooseProfile => "选择配置",
        Message::ModeRule => "规则",
        Message::ModeGlobal => "全局",
        Message::ModeDirect => "直连",
        Message::ActiveProfile => "当前配置",
        Message::OverviewCurrentProfile => "当前配置",
        Message::OverviewAppliedProfile => "已应用配置",
        Message::OverviewAwaitingProfile => "等待确认配置",
        Message::OverviewProxyChecking => "正在检查",
        Message::OverviewProxyOff => "Paw 未接管",
        Message::OverviewProxyOwned => "Paw 已启用",
        Message::OverviewProxyRecovery => "发现恢复记录",
        Message::OverviewProxyUnknown => "归属未知",
        Message::OverviewProxyError => "出错",
        Message::OverviewProxyReviewRecovery => "查看恢复选项",
        Message::OverviewProxyReviewError => "查看错误",
        Message::OverviewStarting => "正在启动…",
        Message::OverviewNeedsAttention => "需要处理",
        Message::OverviewEngineError => "Meow 遇到错误",
        Message::OverviewEngineErrorHint => "重试前可先查看错误详情。",
        Message::OverviewEngineErrorDetails => "核心错误详情",
        Message::OverviewStopped => "已停止",
        Message::OverviewNoListener => "未监听",
        Message::OverviewUnknownListener => "监听状态尚未确认",
        Message::OverviewUnknownProfile => "已应用的配置尚未确认",
        Message::ListenerAddressCopied => "已复制本地代理地址",
        Message::EnginePathCopied => "已复制内核路径",
        Message::ProfilePathCopied => "已复制配置路径",
        Message::EngineErrorCopied => "已复制内核错误详情",
        Message::OverviewNoRunningProfile => "没有运行中的配置",
        Message::OverviewUnconfirmedProfile => "运行中的配置尚未确认",
        Message::OverviewNextProfile => "下次会话",
        Message::OverviewRefreshSubscription => "刷新订阅",
        Message::OverviewCurrentRoute => "当前路线",
        Message::OverviewProxyMode => "代理模式",
        Message::OverviewProxyModeWaiting => "Meow 核心就绪后可切换。",
        Message::ProxyDesktopUnsupported => "此平台不支持切换代理模式。",
        Message::OverviewProxyModeRule => "按配置中的规则分流。",
        Message::OverviewProxyModeGlobal => "通过全局代理组转发流量。",
        Message::OverviewProxyModeDirect => "直接连接，不经过代理节点。",
        Message::OverviewRouteUnavailable => "路线信息不可用",
        Message::OverviewRouteSelections => "代理组选择 · 不同规则可能使用不同路线",
        Message::OverviewLocateRoute => "定位当前节点",
        Message::OverviewGlobalSelection => "全局代理组选择",
        Message::OverviewDirectRoute => "直连模式",
        Message::Configuration => "配置文件",
        Message::ProxyGroups => "代理组",
        Message::SelectedRoutes => "已选路线",
        Message::Network => "网络",
        Message::MeowEngine => "Meow 引擎",
        Message::ManagedSession => "托管会话",
        Message::LocalListener => "本地监听",
        Message::SystemProxy => "系统代理",
        Message::ExistingSystemProxy => "现有系统代理",
        Message::Copy => "复制",
        Message::ShowDetails => "显示详情",
        Message::HideDetails => "隐藏详情",
        Message::Filter => "筛选",
        Message::JumpToGroup => "跳转到代理组",
        Message::Providers => "提供者",
        Message::ManageProviders => "管理提供者",
        Message::ProxySearch => "搜索代理组和节点（Ctrl+F）",
        Message::ProxySearchClear => "清除并关闭搜索",
        Message::ProxySearchClose => "关闭搜索",
        Message::ProviderLastUpdate => "上次更新",
        Message::ProviderQuota => "流量额度",
        Message::ProviderQuotaUnknown => "未知",
        Message::ProviderTypeUnknown => "类型未知",
        Message::ProviderEmpty => "当前清单中没有代理提供者。",
        Message::ProviderDataStale => "提供者数据可能已过期，刷新已停用。",
        Message::ProviderDataUnavailable => "提供者数据不可用，刷新已停用。",
        Message::ProviderReadRetrying => "无法读取提供者。数据恢复后，此面板会自动更新。",
        Message::ProviderCountUnavailable => "节点数量不可用",
        Message::NoCandidateRoutes => "此组没有候选路线。",
        Message::SortDefault => "排序：默认",
        Message::SortLatency => "排序：延迟",
        Message::SortName => "排序：名称",
        Message::Test => "测试",
        Message::Refresh => "刷新",
        Message::MixedProxyPort => "混合代理端口",
        Message::SystemProxyHelp => {
            "修改当前账号的桌面 HTTP/HTTPS 代理，仅影响遵循桌面代理设置的应用。"
        }
        Message::SystemProxyChecking => "正在检查桌面支持…",
        Message::SystemProxyUnavailable => "当前桌面会话不支持。",
        Message::SystemProxyOff => "Paw 未接管；其他桌面代理设置可能仍在生效。",
        Message::SystemProxyOn => "已为当前 Paw 会话启用。",
        Message::SystemProxyActive => "已启用",
        Message::SystemProxyInactive => "未启用",
        Message::SystemProxyRecovery => "发现恢复记录。仅在系统设置仍匹配时才会恢复。",
        Message::SystemProxyBlocked => "无法确认桌面代理归属。",
        Message::SystemProxyEnable => "启用系统代理",
        Message::SystemProxyReviewEnable => "启用…",
        Message::SystemProxyConsentPrompt => {
            "Paw 会临时替换当前账号的桌面代理，包括其他应用设置的代理。只要这些设置仍由 Paw 管理，关闭代理或停止会话时就会恢复原值。"
        }
        Message::SystemProxyConfirmEnable => "在此会话启用",
        Message::SystemProxyCancelEnable => "取消",
        Message::SystemProxyDisable => "关闭并恢复",
        Message::SystemProxyRestore => "恢复之前的设置",
        Message::SystemProxyRefresh => "重新检查",

        Message::MixedProxyPortHelp => "仅监听 127.0.0.1，下次启动内核时生效。",
        Message::MixedProxyPortCli => "本次启动参数优先；重启 Paw 后使用保存的端口。",
        Message::MixedProxyPortSave => "保存端口",
        Message::MixedProxyPortSaved => "端口已保存，当前会话不受影响。",
        Message::MixedProxyPortConflictHelp => {
            "请在设置中更换端口。Paw 不会停止正在使用该端口的服务。"
        }
        Message::MixedProxyPortOpenSettings => "更改本地代理端口",
        Message::EngineSession => "托管内核",
        Message::MixedProxyPortInvalid => "请输入 1 到 65535 之间的端口。",
        Message::MixedProxyPortSaveFailed => "未能保存混合代理端口。",
        Message::Theme => "外观",
        Message::ThemeLight => "浅色",
        Message::ThemeDark => "深色",
        Message::ThemePreviewOverride => "本次启动已通过 --dark-preview 指定深色外观。",
        Message::ThemeSaveFailed => "未能保存外观偏好。",
        Message::ReduceMotion => "减少动态效果",
        Message::ReduceMotionDescription => "减少界面动画，立即生效。",
        Message::ReduceMotionSaveFailed => "未能保存动态效果偏好。",
        Message::ProviderNoUsage => "暂无流量用量信息",
        Message::ProviderAwaitingUpdate => "等待首次更新",
        Message::ProviderRefreshing => "正在刷新…",
        Message::ProviderRefreshAll => "刷新所有 HTTP 代理集合",
        Message::ProviderRefreshBatchLimit => "HTTP 代理集合超过 32 个，请单独刷新。",
        Message::ProviderRefreshProgress => "刷新结果",
        Message::ProviderRefreshSucceeded => "已刷新",
        Message::ProviderRefreshFailed => "刷新失败",
        Message::ProviderRefreshUnknown => "结果未知",
        Message::ProviderRefreshNotAttempted => "未尝试",
        Message::ProviderRefreshRestartRequired => {
            "上一次刷新可能仍在进行。请停止并重新启动 Meow，再刷新或应用配置。"
        }
        Message::ProviderRefreshBusy => "另一个代理集合正在刷新",
        Message::ProviderRefreshUnavailable => "刷新不可用",
        Message::LatencyTestDescription => "延迟测试 · Meow 通过所选代理访问此 HTTPS 地址。",
        Message::NoMatchingGroups => "没有匹配的代理组",
        Message::TryAnotherRoute => "请尝试其他路线或代理组名称。",
        Message::NoProxyGroups => "暂无代理组",
        Message::StartToViewGroups => "在配置页应用配置后，即可查看代理组。",
        Message::ProxyRoutesWaiting => "正在加载代理组",
        Message::ProxyRoutesWaitingDetail => "控制器尚未提供当前路线。",
        Message::ProxyRoutesRetry => "控制器未返回路线，Paw 将自动重试。",
        Message::Route => "条路线",
        Message::Routes => "条路线",
        Message::Groups => "个代理组",
        Message::Node => "个节点",
        Message::Nodes => "个节点",
        Message::System => "系统",
        Message::SystemProxyDescription => "只有主动启用时，Paw 才会修改桌面代理。",
        Message::TunMode => "TUN 模式",
        Message::TunDescription => "此版本不支持虚拟网络接口。",
        Message::ListenerDescription => "只有配置为使用 Paw 的应用才会通过它连接。",
        Message::Unmanaged => "未管理",
        Message::Unavailable => "不可用",
        Message::Loopback => "仅本机",
        Message::KeepRunning => "继续运行",
        Message::NoExecutableSelected => "未选择可执行文件",
        Message::UnlockApplyProfile => "在配置页应用配置后，即可检测路线。",
        Message::UnlockChooseGroup => "为代理组运行检测",
        Message::UnlockGroup => "代理组",
        Message::UnlockCancel => "取消检测",
        Message::UnlockChecking => "正在检测路线…",
        Message::UnlockCancelling => "正在等待当前检测结束…",
        Message::UnlockUnsupportedCore => "指定路线检测需要兼容的 Meow 核心。",
        Message::UnlockNoRoutes => "请选择包含可检测路线的代理组。",
        Message::UnlockComplete => "检测完成",
        Message::UnlockRankDetail => "按通过的检测数排序，数量相同时，总延迟较低的路线排在前面。",
        Message::UnlockCancelled => "已取消",
        Message::UnlockUnavailableDetail => "无法通过托管核心运行检测。",
        Message::UnlockPlatformUnavailable => "托管路线检测需要 Linux 或 Windows。",
        Message::UnlockPending => "等待中",
        Message::UnlockNotRun => "未执行",
        Message::UnlockPassed => "通过",
        Message::UnlockTimedOut => "超时",
        Message::UnlockCheckFailed => "检测失败",
        Message::MeowExecutable => "Meow 可执行文件",
        Message::Browse => "浏览…",
        Message::HideFullPath => "隐藏完整路径",
        Message::ShowFullPath => "显示完整路径",
        Message::CopyPath => "复制路径",
        Message::Language => "语言",
        Message::SettingsReadOnly => "只读状态",
        Message::EngineLocked => "已锁定",
        Message::SavedLanguage => "已保存的选择",
        Message::CurrentLanguage => "本次启动使用的语言",
        Message::LanguageSystem => "跟随系统",
        Message::LanguageRestart => "重启 Paw 后应用已保存的更改。启动时指定的语言优先。",
        Message::LanguageUnavailable => "首选项无法持久保存，因此无法选择语言。",
        Message::LanguageSaveFailed => "无法保存语言选择。已保存的选择未更改。",
        Message::TrayBehavior => "托盘行为",
        Message::TrayDescription => "桌面托盘可用时，关闭窗口后 Paw 继续运行。",
        Message::TrayDisabled => "托盘已禁用",
        Message::TrayUnavailable => "托盘不可用",
        Message::TrayQuitDescription => "关闭窗口会请求退出，而不是隐藏到托盘。",
        Message::ApplicationVersion => "应用版本",
        Message::QuitApplication => "退出应用",
        Message::QuitDescription => "退出时也会停止托管的引擎。",
        Message::QuitPaw => "退出 Meow Paw",
        Message::NoProfileSelected => "未选择配置",
        Message::Subscription => "订阅",
        Message::ImportYamlCopies => "导入 YAML 副本",
        Message::DropYamlCopies => "将 YAML 文件拖到这里，导入副本而不切换配置。",
        Message::AttachLocalYaml => "使用现有文件",
        Message::ImportingYamlCopies => "正在导入 YAML 副本…",
        Message::PickYamlCopies => "选择要导入的 YAML 文件",
        Message::LocalYamlImportFailed => "无法保存导入的配置，未添加任何配置。",
        Message::LocalYamlPickerFailed => "无法打开 YAML 文件选择器。",
        Message::ImportLocalYaml => "导入本地 YAML",
        Message::AddSubscription => "添加 HTTPS 订阅",
        Message::SubscriptionUrl => "HTTPS 订阅地址",
        Message::ProfileImport => "导入",
        Message::ProfileNew => "新建",
        Message::ProfileNewLocal => "新建本地配置",
        Message::ProfileNewName => "文件名",
        Message::ProfileCreate => "新建",
        Message::ProfileCreateInvalid => "请输入有效的文件名和 YAML 配置。",
        Message::ImportSubscription => "导入订阅",
        Message::CancelSubscription => "取消",
        Message::RenameSubscription => "重命名",
        Message::RemoveSubscription => "移除订阅",
        Message::DetachSubscription => "忘记配置引用",
        Message::SubscriptionDetached => "已忘记配置引用。现在可以移除订阅。",
        Message::ConfirmRemoveSubscription => "移除本地订阅",
        Message::RemoveSubscriptionDetail => {
            "要从 Paw 移除此已保存的订阅及其下载副本吗？不会向提供者发送任何信息。此操作无法撤销。"
        }
        Message::SubscriptionRemoveBlocked => {
            "移除订阅前，请停止引擎、选择其他配置并忘记此配置引用。"
        }
        Message::SubscriptionRemoveFailed => "无法移除已保存的订阅，Paw 会尽可能保留它。",
        Message::SubscriptionRemoved => "已从 Paw 移除保存的订阅。",
        Message::SubscriptionName => "本地名称，最多 80 个字符（留空则使用 ID）",
        Message::SubscriptionNameTooLong => "名称不能超过 80 个字符。",
        Message::SaveSubscriptionName => "保存",
        Message::SavingSubscriptionName => "正在保存名称…",
        Message::SubscriptionNameSaveFailed => "无法保存订阅名称",
        Message::DownloadingSubscription => "正在下载订阅…",
        Message::LiveApplyWarning => "实时应用和重新加载会保持 Meow 运行，但可能断开活动连接。",
        Message::NoLocalProfiles => "暂无本地配置",
        Message::ProfileNameFilter => "筛选配置名称",
        Message::NoMatchingProfiles => "没有匹配的配置",
        Message::ProfileFilterDetail => "请尝试其他配置名称。",
        Message::ImportYamlDetail => "导入 YAML 文件。Paw 会为会话准备单独的副本，不会更改原文件。",
        Message::SubscriptionManualOnly => "仅手动刷新",
        Message::SubscriptionAutoEnabled => "自动刷新已开启 · 只保存更新",
        Message::SubscriptionEnableAuto => "启用自动刷新",
        Message::SubscriptionDisableAuto => "停用自动刷新",
        Message::SubscriptionSavingAuto => "正在保存刷新偏好…",
        Message::SubscriptionAutoSaved => "自动刷新偏好已保存。",
        Message::SubscriptionAutoSaveFailed => "无法保存自动刷新偏好。",
        Message::SubscriptionAutoRefreshed => "自动刷新已保存。运行中的配置不变。",
        Message::SubscriptionAutoRefreshFailed => "一个订阅自动刷新失败。",
        Message::SubscriptionLocalInterval => "本地覆盖",
        Message::SubscriptionProviderInterval => "提供者建议",
        Message::SubscriptionDetail => "HTTPS 订阅",
        Message::LocalProfileSource => "本地 YAML 文件",
        Message::EditLocalProfile => "编辑导入的 YAML",
        Message::EditLocalProfileWarning => {
            "仅编辑此导入副本，不修改原文件或运行中的配置。编辑器可能显示此副本中的私密内容。"
        }
        Message::EditLocalProfileOpenFailed => "无法打开此导入的 YAML 副本。",
        Message::EditLocalProfileLoading => "正在打开导入的 YAML…",
        Message::EditLocalProfileValidate => "验证 YAML",
        Message::EditLocalProfileValid => "已通过 Paw 的 YAML 检查，尚未保存。",
        Message::EditLocalProfileInvalid => "YAML 无效，或使用了 Paw 无法管理的设置。",
        Message::EditLocalProfileConflict => {
            "打开后文件已被更改。请关闭并重新打开，不会覆盖他人的修改。"
        }
        Message::EditLocalProfileSave => "保存副本",
        Message::EditLocalProfileSaving => "正在检查导入的 YAML…",
        Message::EditLocalProfileSaved => "已保存导入的 YAML。重新加载配置后才会生效。",
        Message::EditLocalProfileSaveFailed => "无法保存导入的 YAML。",
        Message::EditLocalProfileClose => "关闭编辑器",
        Message::RuntimeSettings => "运行设置",
        Message::ShowRuntimeSettings => "查看运行设置",
        Message::HideRuntimeSettings => "收起运行设置",
        Message::RuntimeSettingsPrivate => "仅供查看，不显示配置原文或凭据。",
        Message::RuntimeRoutingMode => "路由模式",
        Message::RuntimeTunDisabled => "托管会话中关闭",
        Message::Running => "运行中",
        Message::NextSession => "下次会话",
        Message::Applying => "正在应用…",
        Message::Reload => "重新加载",
        Message::ProfileApplyNeedsEngine => "请先在设置中选择 Meow 可执行文件。",
        Message::ApplyProfile => "应用",
        Message::ApplyLive => "实时应用",
        Message::Use => "使用",
        Message::UseOnNextStart => "下次启动时使用",
        Message::ShowProfilePath => "查看路径",
        Message::HideProfilePath => "隐藏路径",
        Message::CopyProfilePath => "复制路径",
        Message::Forget => "移除",
        Message::LastStartDiagnostics => "上次启动尝试的诊断信息",
        Message::ChooseYaml => "选择 Meow YAML",
        Message::FilePickerNoLocalFile => "未选择本地文件。请选择此设备上的文件。",
        Message::FilePickerCancelWait => "取消等待",
        Message::FilePickerWaiting => "正在等待系统文件选择器…",
        Message::ChooseMeowExecutable => "选择 Meow 可执行文件",
        Message::FilePickerFailed => "无法打开文件选择器。请检查系统文件选择器后重试。",
        Message::ListSubscriptionsFailed => "无法列出已保存的订阅。",
        Message::SubscriptionSaved => "订阅已保存。准备就绪后请选择使用或实时应用。",
        Message::SubscriptionImportStarting => "订阅已保存，正在启动 Meow…",
        Message::SubscriptionImportRunning => "订阅已保存并运行。",
        Message::SubscriptionImportNotRunning => "订阅已保存，但 Meow 未启动。可在配置页手动应用。",
        Message::SubscriptionRefreshed => "订阅已刷新并保存。",
        Message::RefreshSubscriptions => "批量刷新订阅",
        Message::SubscriptionBatchTitle => "订阅刷新结果",
        Message::SubscriptionBatchSaveOnly => "只保存更新。重新加载当前订阅后才会使用更新。",
        Message::SubscriptionBatchCancel => "完成当前订阅后停止",
        Message::SubscriptionBatchStopping => "完成当前订阅后将停止…",
        Message::SubscriptionBatchDismiss => "关闭结果",
        Message::SubscriptionBatchNotStarted => "未开始",
        Message::SubscriptionBatchQueued => "排队刷新",
        Message::ApplyingRefreshedSubscription => "订阅已保存，正在应用到 Meow…",
        Message::SubscriptionRefreshedAndApplied => "订阅已刷新并应用。",
        Message::SubscriptionRefreshedNotApplied => "订阅已保存，但未应用。可在配置页手动应用。",
        Message::SubscriptionRefreshedUnconfirmed => "订阅已保存，但 Meow 未确认已应用。",
        Message::ChooseExistingYaml => "请选择存在的本地 YAML 文件。",
        Message::InvalidSubscriptionUrl => "请输入不含用户信息或片段的 HTTPS 订阅地址。",
        Message::SubscriptionDownloadFailed => "无法下载订阅",
        Message::SubscriptionTooLarge => "订阅配置超过大小限制",
        Message::SubscriptionInvalidText => "订阅返回的内容不是 UTF-8 文本",
        Message::SubscriptionInvalidProfile => "订阅配置无效",
        Message::SubscriptionNoProxies => "订阅中没有代理或代理提供者",
        Message::SubscriptionSaveFailed => "无法保存订阅",
        Message::SubscriptionReadFailed => "无法读取已保存的订阅",
        Message::CheckSavedSubscription => "检查本地副本",
        Message::CheckingSavedSubscription => "正在检查已保存的订阅",
        Message::SavedSubscriptionReadable => "已确认订阅副本可读",
        Message::SubscriptionRefreshSaveFailed => "无法保存刷新后的订阅",
        Message::SubscriptionWriteConflict => "订阅正忙或已更改，请重试。",
        Message::ActiveConnections => "个活动连接",
        Message::ActiveTab => "活动",
        Message::ClosedTab => "已关闭",
        Message::NoClosedConnections => "尚无已记录的关闭连接",
        Message::NoClosedConnectionsDetail => "当前会话中观察到关闭的连接会显示在这里。",
        Message::LiveConnectionsUnavailable => "无法获取实时连接",
        Message::LiveConnectionsUnavailableDetail => "正在等待实时连接数据。",
        Message::NoActiveConnections => "暂无活动连接",
        Message::ListenerConnectionsDetail => "由 Paw 监听器处理的流量会显示在这里。",
        Message::NoMatchingConnections => "没有匹配的连接",
        Message::ConnectionFilterDetail => {
            "更改或清除筛选条件。可搜索目标地址、策略链、匹配规则、传输协议或已识别的进程。"
        }
        Message::SortAscending => "升序",
        Message::SortDescending => "降序",
        Message::ConnectionSortOriginal => "排序：原始顺序",
        Message::ConnectionSortDestination => "排序：目标地址",
        Message::ConnectionSortTotalData => "排序：流量从高到低",
        Message::ConnectionSortLiveRate => "排序：实时速率",
        Message::StartToViewConnections => "在配置页应用配置后，即可监控实时连接。",
        Message::DestinationColumn => "目标地址",
        Message::ConnectionTransfersColumn => "已传输",
        Message::RouteColumn => "路线",
        Message::RuleColumn => "规则",
        Message::CloseConnection => "关闭",
        Message::CloseConnectionAction => "关闭连接",
        Message::CloseMatchingReview => "关闭匹配项…",
        Message::CloseMatchingConfirm => "关闭已确认的连接",
        Message::CloseMatchingPending => "正在关闭已确认的连接…",
        Message::CloseMatchingUnavailable => "无法关闭匹配项",
        Message::CloseMatchingCancel => "取消",
        Message::CloseMatchingScope => "仅处理下方列出的活动连接，不会关闭新出现或不匹配的连接。",

        Message::ConnectionDetails => "详情",
        Message::CloseDetails => "关闭详情",
        Message::Transport => "传输协议",
        Message::UnknownValue => "未知",
        Message::CurrentSampleTotals => "最近报告的总量 · 活动采样",
        Message::ClosedSampleTotals => "最近报告的总量 · 关闭前最后一次采样",

        Message::RuleSets => "规则集",
        Message::ReadRuleSets => "读取规则集",
        Message::ReadingRuleSets => "正在读取规则集…",
        Message::RuleSetRefreshScope => {
            "可刷新 HTTP 或本地文件规则集，无需重载配置。内联规则集无法刷新。"
        }
        Message::RuleSetsNotLoaded => "尚未加载规则集。",
        Message::RuleSetsEmpty => "未找到规则集。",
        Message::RuleSetsUnavailable => "无法从控制器读取规则集。",
        Message::RuleSetSource => "来源",
        Message::RuleSetCount => "规则数",
        Message::RuleSetUpdated => "更新时间",
        Message::RuleSetRedacted => "[已隐藏]",
        Message::RefreshRules => "刷新规则",
        Message::RuleLineColumn => "行号",
        Message::RulePayloadFilter => "搜索匹配内容",
        Message::NoMatchingRules => "没有匹配的规则",
        Message::EmptyRuleSnapshot => "没有规则",
        Message::EmptyRuleSnapshotDetail => "运行中的内核返回了空规则列表。",
        Message::TelemetryTransitionDetail => "内核就绪后，此处会自动更新。",
        Message::RuleFilterDetail => "更改或清除匹配内容搜索。",
        Message::PreviousRulesPage => "上一页",
        Message::NextRulesPage => "下一页",
        Message::RuleTypeColumn => "类型",
        Message::RuleMatchColumn => "匹配内容",
        Message::RulePolicyColumn => "策略",
        Message::NoRuleSnapshot => "暂无规则快照",
        Message::RefreshRulesDetail => "刷新以读取 Meow 的实时规则。",
        Message::NoRunningSession => "没有运行中的会话",
        Message::StartToViewRules => "在配置页应用配置后，即可查看规则顺序和路由策略。",
        Message::LogLevelAll => "全部级别",
        Message::LogLevelDebug => "调试",
        Message::LogLevelInfo => "信息",
        Message::LogLevelWarn => "警告",
        Message::LogLevelError => "错误",
        Message::NoMatchingLogs => "没有匹配的日志",
        Message::LogFilterDetail => "请尝试其他搜索词或级别。",
        Message::ClearLogs => "清空",
        Message::ClearLiveLogs => "清空实时日志",
        Message::PauseLogs => "暂停视图",
        Message::ResumeLogs => "恢复",
        Message::LogNewestFirst => "排序：最新在前",
        Message::LogOldestFirst => "排序：最早在前",
        Message::LogsPausedCaption => "视图已暂停 · 实时日志仍在记录；恢复后显示最新日志。",
        Message::PausedLogsEmpty => "暂停时没有日志",
        Message::PausedLogsEmptyDetail => "恢复后可查看当前日志。",
        Message::WaitingForLogs => "等待日志",
        Message::WaitingForLogsDetail => "此 Meow 会话的新消息会显示在这里。",
        Message::StartToViewLogs => {
            "在配置页应用配置后，即可查看 Meow 的实时日志。日志仅在当前会话中保留。"
        }
    }
}

/// Read the user's platform preference without changing process or system settings.
#[cfg(not(windows))]
pub fn system_locale() -> Option<String> {
    posix_locale(["LC_ALL", "LC_MESSAGES", "LANG"].map(std::env::var_os))
}

#[cfg(not(windows))]
fn posix_locale(values: [Option<std::ffi::OsString>; 3]) -> Option<String> {
    values
        .into_iter()
        .flatten()
        .find_map(|value| (!value.is_empty()).then(|| value.to_string_lossy().into_owned()))
}

#[cfg(windows)]
pub fn system_locale() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    // Windows documents 85 UTF-16 code units as the maximum locale name size.
    let mut name = [0u16; 85];
    // The buffer is writable, correctly sized, and lives through the call.
    let len = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
    if len <= 1 {
        return None;
    }
    String::from_utf16(&name[..len as usize - 1]).ok()
}

#[cfg(test)]
mod tests {
    use super::{Locale, Message};

    #[test]
    fn traffic_chart_text_preserves_time_rate_and_sample_meaning() {
        assert_eq!(
            Locale::En.traffic_chart_history(39),
            "39s ago · gaps unavailable · grey zero"
        );
        assert_eq!(
            Locale::ZhCn.traffic_chart_history(39),
            "39 秒前 · 空隙表示数据不可用 · 灰色表示零流量"
        );
        assert_eq!(
            Locale::En.traffic_chart_peak("1.5 KiB/s"),
            "1.5 KiB/s shared peak · now"
        );
        assert_eq!(
            Locale::ZhCn.traffic_chart_peak("1.5 KiB/s"),
            "共用峰值 1.5 KiB/s · 现在"
        );
        assert_eq!(
            Locale::En.message(Message::TrafficNoSamples),
            "No traffic samples available yet."
        );
        assert_eq!(
            Locale::ZhCn.message(Message::TrafficNoSamples),
            "暂无流量采样数据。"
        );
    }

    #[test]
    fn selection_uses_override_and_falls_back_to_english() {
        for name in ["zh-CN", "zh_CN.UTF-8", "ZH-hans-cn", "zh-Hans"] {
            assert_eq!(Locale::select(Some(name), None), Locale::ZhCn);
        }
        assert_eq!(Locale::select(None, Some("zh_CN.UTF-8")), Locale::ZhCn);
        for name in ["", "zh-TW", "zh", "fr-FR", "C", "not a locale"] {
            assert_eq!(Locale::select(Some(name), Some("zh-CN")), Locale::En);
        }
        assert_eq!(Locale::select(None, None), Locale::En);
        assert_eq!(Locale::select(Some("en-US"), Some("zh-CN")), Locale::En);
    }

    #[test]
    #[cfg(not(windows))]
    fn posix_precedence_skips_empty_values_but_not_unsupported_ones() {
        use super::posix_locale;
        let vars = |values: [Option<&str>; 3]| values.map(|value| value.map(Into::into));
        assert_eq!(
            posix_locale(vars([Some("zh_CN.UTF-8"), Some("en"), Some("fr")])),
            Some("zh_CN.UTF-8".into())
        );
        assert_eq!(
            posix_locale(vars([Some(""), Some("zh-CN"), Some("en")])),
            Some("zh-CN".into())
        );
        assert_eq!(
            posix_locale(vars([None, None, Some("en_US.UTF-8")])),
            Some("en_US.UTF-8".into())
        );
        assert_eq!(posix_locale(vars([None, Some(""), None])), None);
        let selected = posix_locale(vars([Some("fr"), Some("zh-CN"), None]));
        assert_eq!(Locale::select(None, selected.as_deref()), Locale::En);
    }

    #[test]
    fn catalogs_cover_each_shell_key() {
        let keys = [
            Message::AppTitle,
            Message::Home,
            Message::Proxies,
            Message::Profiles,
            Message::Connections,
            Message::Rules,
            Message::Logs,
            Message::Unlock,
            Message::Settings,
            Message::Traffic,
            Message::TrafficActivity,
            Message::SessionTotal,
            Message::Upload,
            Message::Download,
            Message::Stopping,
            Message::ChooseEngine,
            Message::ChooseProfile,
            Message::ModeRule,
            Message::ModeGlobal,
            Message::ModeDirect,
            Message::Language,
            Message::SettingsReadOnly,
            Message::EngineLocked,
            Message::SavedLanguage,
            Message::CurrentLanguage,
            Message::LanguageSystem,
            Message::LanguageRestart,
            Message::LanguageUnavailable,
            Message::LanguageSaveFailed,
        ];
        for key in keys {
            assert!(!Locale::En.message(key).is_empty(), "English: {key:?}");
            assert!(!Locale::ZhCn.message(key).is_empty(), "Chinese: {key:?}");
        }
        assert_eq!(Locale::En.message(Message::Home), "Home");
        assert_eq!(Locale::ZhCn.message(Message::Home), "首页");
    }
    #[test]
    fn profile_action_names_distinguish_staging_from_live_changes() {
        let profile = "Travel";
        for (action, en, zh) in [
            (
                Message::UseOnNextStart,
                "Use on next start",
                "下次启动时使用",
            ),
            (Message::ShowProfilePath, "Show path", "查看路径"),
            (Message::HideProfilePath, "Hide path", "隐藏路径"),
            (Message::CopyProfilePath, "Copy path", "复制路径"),
            (Message::ApplyLive, "Apply live", "实时应用"),
            (Message::Reload, "Reload", "重新加载"),
        ] {
            assert_eq!(Locale::En.message(action), en);
            assert_eq!(Locale::ZhCn.message(action), zh);
            assert_eq!(
                Locale::En.profile_action_label(action, profile),
                format!("{en}: {profile}")
            );
            assert_eq!(
                Locale::ZhCn.profile_action_label(action, profile),
                format!("{zh}：{profile}")
            );
        }
        assert_ne!(
            Locale::En.profile_action_label(Message::UseOnNextStart, profile),
            Locale::En.profile_action_label(Message::UseOnNextStart, "Home")
        );
    }

    #[test]
    fn file_picker_controls_and_failure_are_localized() {
        assert_eq!(
            Locale::ZhCn.message(Message::FilePickerCancelWait),
            "取消等待"
        );
        assert_eq!(
            Locale::En.message(Message::FilePickerNoLocalFile),
            "No local file selected. Choose a file on this device."
        );
        assert_eq!(
            Locale::En.message(Message::ChooseMeowExecutable),
            "Choose Meow executable"
        );
        assert_eq!(
            Locale::ZhCn.message(Message::ChooseMeowExecutable),
            "选择 Meow 可执行文件"
        );
        assert_eq!(
            Locale::ZhCn.message(Message::FilePickerFailed),
            "无法打开文件选择器。请检查系统文件选择器后重试。"
        );
    }

    #[test]
    fn overview_state_labels_are_localized() {
        let cases = [
            (
                Message::OverviewAppliedProfile,
                "Applied profile",
                "已应用配置",
            ),
            (
                Message::OverviewAwaitingProfile,
                "Awaiting profile confirmation",
                "等待确认配置",
            ),
            (Message::OverviewProxyChecking, "Checking", "正在检查"),
            (
                Message::OverviewProxyOff,
                "Not managed by Paw",
                "Paw 未接管",
            ),
            (Message::OverviewProxyOwned, "On for Paw", "Paw 已启用"),
            (
                Message::OverviewProxyRecovery,
                "Recovery record present",
                "发现恢复记录",
            ),
            (
                Message::OverviewProxyUnknown,
                "Ownership unknown",
                "归属未知",
            ),
            (Message::OverviewProxyError, "Error", "出错"),
            (
                Message::OverviewProxyReviewRecovery,
                "Review recovery",
                "查看恢复选项",
            ),
            (
                Message::OverviewProxyReviewError,
                "Review error",
                "查看错误",
            ),
            (
                Message::OverviewCurrentProfile,
                "Current profile",
                "当前配置",
            ),
            (
                Message::OverviewNoRunningProfile,
                "No running profile",
                "没有运行中的配置",
            ),
            (
                Message::OverviewUnconfirmedProfile,
                "Running profile unconfirmed",
                "运行中的配置尚未确认",
            ),
            (Message::OverviewNextProfile, "Next session", "下次会话"),
            (
                Message::OverviewRefreshSubscription,
                "Refresh subscription",
                "刷新订阅",
            ),
            (Message::OverviewCurrentRoute, "Current route", "当前路线"),
            (
                Message::OverviewRouteUnavailable,
                "Route information unavailable",
                "路线信息不可用",
            ),
            (
                Message::OverviewRouteSelections,
                "Group selections · Rules may use different routes",
                "代理组选择 · 不同规则可能使用不同路线",
            ),
            (
                Message::OverviewGlobalSelection,
                "Global group selection",
                "全局代理组选择",
            ),
            (Message::OverviewDirectRoute, "Direct mode", "直连模式"),
        ];
        for (key, english, chinese) in cases {
            assert_eq!(Locale::En.message(key), english);
            assert_eq!(Locale::ZhCn.message(key), chinese);
        }
    }

    #[test]
    fn settings_badges_and_unlock_help_are_localized() {
        let cases = [
            (Message::Unlock, "Route diagnostics", "线路检测"),
            (Message::SearchSettings, "Search settings", "搜索设置"),
            (
                Message::NoMatchingSettings,
                "No matching settings",
                "没有匹配的设置",
            ),
            (Message::Unmanaged, "Unmanaged", "未管理"),
            (Message::Unavailable, "Unavailable", "不可用"),
            (Message::Loopback, "Local only", "仅本机"),
            (Message::KeepRunning, "Keep running", "继续运行"),
            (
                Message::NoExecutableSelected,
                "No executable selected",
                "未选择可执行文件",
            ),
            (
                Message::UnlockUnavailableDetail,
                "Could not run checks through the managed core.",
                "无法通过托管核心运行检测。",
            ),
        ];
        for (key, en, zh) in cases {
            assert_eq!(Locale::En.message(key), en, "English: {key:?}");
            assert_eq!(Locale::ZhCn.message(key), zh, "Chinese: {key:?}");
            assert_eq!(Locale::select(Some("unsupported"), None).message(key), en);
        }
    }
    #[test]
    fn overview_engine_error_copy_is_localized() {
        for (key, en, zh) in [
            (
                Message::OverviewUnknownListener,
                "Listener status unconfirmed",
                "监听状态尚未确认",
            ),
            (
                Message::OverviewUnknownProfile,
                "Applied profile unconfirmed",
                "已应用的配置尚未确认",
            ),
            (
                Message::OverviewEngineError,
                "Meow reported an error",
                "Meow 遇到错误",
            ),
            (
                Message::OverviewEngineErrorHint,
                "Check the details before retrying.",
                "重试前可先查看错误详情。",
            ),
            (
                Message::OverviewEngineErrorDetails,
                "Engine error details",
                "核心错误详情",
            ),
        ] {
            assert_eq!(Locale::En.message(key), en);
            assert_eq!(Locale::ZhCn.message(key), zh);
        }
    }

    #[test]
    fn overview_route_excess_is_localized() {
        assert_eq!(Locale::En.overview_route_excess(1), "1 more group");
        assert_eq!(Locale::En.overview_route_excess(27), "27 more groups");
        assert_eq!(Locale::ZhCn.overview_route_excess(27), "另有 27 个代理组");
    }

    #[test]
    fn connection_match_counts_are_localized() {
        assert_eq!(Locale::En.connection_match_count(2, 7), "2 of 7 active");
        assert_eq!(
            Locale::ZhCn.connection_match_count(0, 7),
            "7 个活动连接中匹配 0 个"
        );
    }

    #[test]
    fn log_review_controls_are_localized() {
        for (message, english, chinese) in [
            (Message::PauseLogs, "Pause view", "暂停视图"),
            (Message::ResumeLogs, "Resume", "恢复"),
            (
                Message::LogNewestFirst,
                "Order: Newest first",
                "排序：最新在前",
            ),
            (
                Message::LogOldestFirst,
                "Order: Oldest first",
                "排序：最早在前",
            ),
            (Message::ClearLiveLogs, "Clear live logs", "清空实时日志"),
            (
                Message::LogsPausedCaption,
                "View paused · Live logs continue; resume to catch up.",
                "视图已暂停 · 实时日志仍在记录；恢复后显示最新日志。",
            ),
            (
                Message::PausedLogsEmpty,
                "No entries when paused",
                "暂停时没有日志",
            ),
            (
                Message::PausedLogsEmptyDetail,
                "Resume to see current log entries.",
                "恢复后可查看当前日志。",
            ),
        ] {
            assert_eq!(Locale::En.message(message), english);
            assert_eq!(Locale::ZhCn.message(message), chinese);
        }
    }

    #[test]
    fn visible_log_counts_cover_both_locales() {
        assert_eq!(
            Locale::En.visible_log_count(0, 3),
            "0 of 3 retained entries visible"
        );
        assert_eq!(
            Locale::ZhCn.visible_log_count(2, 3),
            "保留 3 条日志，显示 2 条"
        );
    }

    #[test]
    fn closed_connection_counts_and_session_limit_are_localized() {
        assert_eq!(Locale::En.closed_connection_count(2, 7, false), "7 closed");
        assert_eq!(
            Locale::En.closed_connection_count(2, 7, true),
            "2 of 7 closed"
        );
        assert_eq!(
            Locale::ZhCn.closed_connection_count(2, 7, false),
            "7 个已关闭连接"
        );
        assert_eq!(
            Locale::ZhCn.closed_connection_count(2, 7, true),
            "7 个已关闭连接中匹配 2 个"
        );
        assert_eq!(
            Locale::En.closed_connection_history_detail(100),
            "Read-only · Up to 100 closures observed in this session."
        );
        assert_eq!(
            Locale::ZhCn.closed_connection_history_detail(100),
            "只读 · 仅显示本次会话中观察到关闭的连接，最多 100 条。"
        );
    }

    #[test]
    fn rules_and_logs_catalog() {
        let cases = [
            (Message::RuleSets, "Rule sets", "规则集"),
            (Message::ReadRuleSets, "Read rule sets", "读取规则集"),
            (
                Message::ReadingRuleSets,
                "Reading rule sets…",
                "正在读取规则集…",
            ),
            (
                Message::RuleSetRefreshScope,
                "Refresh a remote (HTTP) or local file rule set without reloading the profile. Inline rule sets cannot be refreshed.",
                "可刷新 HTTP 或本地文件规则集，无需重载配置。内联规则集无法刷新。",
            ),
            (
                Message::RuleSetsNotLoaded,
                "Rule sets have not been loaded.",
                "尚未加载规则集。",
            ),
            (
                Message::RuleSetsEmpty,
                "No rule sets found.",
                "未找到规则集。",
            ),
            (
                Message::RuleSetsUnavailable,
                "Could not read rule sets from the controller.",
                "无法从控制器读取规则集。",
            ),
            (Message::RuleSetSource, "Source", "来源"),
            (Message::RuleSetCount, "Rules", "规则数"),
            (Message::RuleSetUpdated, "Updated", "更新时间"),
            (Message::RuleSetRedacted, "[hidden]", "[已隐藏]"),
            (Message::RefreshRules, "Refresh rules", "刷新规则"),
            (Message::RuleLineColumn, "LINE", "行号"),
            (Message::RulePayloadFilter, "Search payload", "搜索匹配内容"),
            (
                Message::NoMatchingRules,
                "No matching rules",
                "没有匹配的规则",
            ),
            (
                Message::RuleFilterDetail,
                "Change or clear the payload search.",
                "更改或清除匹配内容搜索。",
            ),
            (Message::PreviousRulesPage, "Previous", "上一页"),
            (Message::NextRulesPage, "Next", "下一页"),
            (Message::RuleTypeColumn, "TYPE", "类型"),
            (Message::RuleMatchColumn, "MATCH", "匹配内容"),
            (Message::RulePolicyColumn, "POLICY", "策略"),
            (Message::NoRuleSnapshot, "No rule snapshot", "暂无规则快照"),
            (
                Message::RefreshRulesDetail,
                "Refresh to read the live rules from Meow.",
                "刷新以读取 Meow 的实时规则。",
            ),
            (
                Message::NoRunningSession,
                "No running session",
                "没有运行中的会话",
            ),
            (
                Message::StartToViewRules,
                "Apply a profile in Profiles to inspect its rules and routing policies.",
                "在配置页应用配置后，即可查看规则顺序和路由策略。",
            ),
            (Message::ClearLogs, "Clear", "清空"),
            (
                Message::WaitingForLogs,
                "Waiting for log entries",
                "等待日志",
            ),
            (
                Message::WaitingForLogsDetail,
                "New messages from this Meow session appear here.",
                "此 Meow 会话的新消息会显示在这里。",
            ),
            (
                Message::StartToViewLogs,
                "Apply a profile in Profiles to view live Meow logs. Entries are kept only for the current session.",
                "在配置页应用配置后，即可查看 Meow 的实时日志。日志仅在当前会话中保留。",
            ),
        ];
        for (key, en, zh) in cases {
            assert_eq!(Locale::En.message(key), en, "English: {key:?}");
            assert_eq!(Locale::ZhCn.message(key), zh, "Chinese: {key:?}");
            assert_eq!(Locale::select(Some("unsupported"), None).message(key), en);
        }
        assert_eq!(Locale::En.rule_match_count(2, 7), "2 of 7 rules");
        assert_eq!(Locale::ZhCn.rule_match_count(2, 7), "7 条规则中匹配 2 条");
        assert_eq!(
            Locale::En.rule_page_range(101, 150, 150),
            "Showing 101–150 of 150 matches"
        );
        assert_eq!(
            Locale::ZhCn.rule_page_range(101, 150, 150),
            "显示 150 条匹配结果中的第 101–150 条"
        );
        for count in [0, 1, 42] {
            assert_eq!(Locale::En.rule_count(count), format!("{count} RULES"));
            assert_eq!(Locale::ZhCn.rule_count(count), format!("{count} 条规则"));
            assert_eq!(
                Locale::En.retained_log_count(count),
                format!("{count} retained entries")
            );
            assert_eq!(
                Locale::ZhCn.retained_log_count(count),
                format!("保留 {count} 条日志")
            );
        }
    }

    #[test]
    fn subscription_name_controls_are_localized() {
        for (message, en, zh) in [
            (Message::RenameSubscription, "Rename", "重命名"),
            (
                Message::SubscriptionName,
                "Local name, up to 80 characters (blank uses the ID)",
                "本地名称，最多 80 个字符（留空则使用 ID）",
            ),
            (Message::SaveSubscriptionName, "Save", "保存"),
            (
                Message::SavingSubscriptionName,
                "Saving name…",
                "正在保存名称…",
            ),
            (
                Message::SubscriptionNameSaveFailed,
                "Could not save the subscription name",
                "无法保存订阅名称",
            ),
        ] {
            assert_eq!(Locale::En.message(message), en);
            assert_eq!(Locale::ZhCn.message(message), zh);
        }
    }

    #[test]
    fn subscription_removal_controls_are_localized() {
        for message in [
            Message::RemoveSubscription,
            Message::DetachSubscription,
            Message::SubscriptionDetached,
            Message::ConfirmRemoveSubscription,
            Message::RemoveSubscriptionDetail,
            Message::SubscriptionRemoveBlocked,
            Message::SubscriptionRemoveFailed,
            Message::SubscriptionRemoved,
        ] {
            assert!(!Locale::En.message(message).is_empty());
            assert!(!Locale::ZhCn.message(message).is_empty());
            assert_ne!(Locale::En.message(message), Locale::ZhCn.message(message));
        }
    }

    #[test]
    fn subscription_metadata_labels_are_localized() {
        assert_eq!(
            Locale::En.message(Message::SubscriptionManualOnly),
            "Manual refresh only"
        );
        assert_eq!(
            Locale::ZhCn.message(Message::SubscriptionManualOnly),
            "仅手动刷新"
        );
        assert_eq!(
            Locale::En.subscription_interval(Message::SubscriptionLocalInterval, 45),
            "Local override: 45 min"
        );
        assert_eq!(
            Locale::ZhCn.subscription_interval(Message::SubscriptionLocalInterval, 45),
            "本地覆盖：45 分钟"
        );
        assert_eq!(
            Locale::En.subscription_interval(Message::SubscriptionProviderInterval, 120),
            "Provider suggests: 120 min"
        );
        assert_eq!(
            Locale::ZhCn.subscription_interval(Message::SubscriptionProviderInterval, 120),
            "提供者建议：120 分钟"
        );
    }

    #[test]
    fn profiles_and_connections_catalog() {
        let cases = [
            (
                Message::NoProfileSelected,
                "No profile selected",
                "未选择配置",
            ),
            (Message::Subscription, "Subscription", "订阅"),
            (
                Message::ImportLocalYaml,
                "Import local YAML",
                "导入本地 YAML",
            ),
            (
                Message::AddSubscription,
                "Add HTTPS subscription",
                "添加 HTTPS 订阅",
            ),
            (
                Message::SubscriptionUrl,
                "HTTPS subscription URL",
                "HTTPS 订阅地址",
            ),
            (
                Message::ImportSubscription,
                "Import subscription",
                "导入订阅",
            ),
            (Message::CancelSubscription, "Cancel", "取消"),
            (
                Message::DownloadingSubscription,
                "Downloading subscription…",
                "正在下载订阅…",
            ),
            (
                Message::LiveApplyWarning,
                "Apply live and Reload keep Meow running, but can disconnect active connections.",
                "实时应用和重新加载会保持 Meow 运行，但可能断开活动连接。",
            ),
            (
                Message::NoLocalProfiles,
                "No local profiles",
                "暂无本地配置",
            ),
            (
                Message::ProfileNameFilter,
                "Filter profile names",
                "筛选配置名称",
            ),
            (
                Message::NoMatchingProfiles,
                "No matching profiles",
                "没有匹配的配置",
            ),
            (
                Message::ProfileFilterDetail,
                "Try another profile name.",
                "请尝试其他配置名称。",
            ),
            (
                Message::ImportYamlDetail,
                "Import a YAML file. Paw prepares a separate session copy and leaves your file unchanged.",
                "导入 YAML 文件。Paw 会为会话准备单独的副本，不会更改原文件。",
            ),
            (
                Message::SubscriptionDetail,
                "HTTPS subscription",
                "HTTPS 订阅",
            ),
            (Message::Running, "Running", "运行中"),
            (Message::NextSession, "Next session", "下次会话"),
            (Message::Applying, "Applying…", "正在应用…"),
            (Message::Reload, "Reload", "重新加载"),
            (Message::ApplyLive, "Apply live", "实时应用"),
            (Message::Use, "Use", "使用"),
            (Message::Forget, "Forget", "移除"),
            (
                Message::LastStartDiagnostics,
                "Diagnostics from the last start attempt",
                "上次启动尝试的诊断信息",
            ),
            (Message::ChooseYaml, "Choose Meow YAML", "选择 Meow YAML"),
            (
                Message::ListSubscriptionsFailed,
                "Could not list saved subscriptions.",
                "无法列出已保存的订阅。",
            ),
            (
                Message::SubscriptionSaved,
                "Subscription saved. Select Use or Apply live when ready.",
                "订阅已保存。准备就绪后请选择使用或实时应用。",
            ),
            (
                Message::SubscriptionRefreshed,
                "Subscription refreshed and saved.",
                "订阅已刷新并保存。",
            ),
            (
                Message::ApplyingRefreshedSubscription,
                "Subscription saved. Applying to Meow…",
                "订阅已保存，正在应用到 Meow…",
            ),
            (
                Message::SubscriptionRefreshedAndApplied,
                "Subscription refreshed and applied.",
                "订阅已刷新并应用。",
            ),
            (
                Message::SubscriptionRefreshedNotApplied,
                "Subscription saved, but not applied. Apply it from Profiles when ready.",
                "订阅已保存，但未应用。可在配置页手动应用。",
            ),
            (
                Message::SubscriptionRefreshedUnconfirmed,
                "Subscription saved, but Meow did not confirm that it was applied.",
                "订阅已保存，但 Meow 未确认已应用。",
            ),
            (
                Message::ChooseExistingYaml,
                "Choose an existing local YAML file.",
                "请选择存在的本地 YAML 文件。",
            ),
            (
                Message::InvalidSubscriptionUrl,
                "Enter an HTTPS subscription URL without user info or a fragment.",
                "请输入不含用户信息或片段的 HTTPS 订阅地址。",
            ),
            (
                Message::SubscriptionDownloadFailed,
                "Could not download the subscription",
                "无法下载订阅",
            ),
            (
                Message::SubscriptionTooLarge,
                "Subscription profile exceeds the size limit",
                "订阅配置超过大小限制",
            ),
            (
                Message::SubscriptionInvalidText,
                "Subscription did not return UTF-8 text",
                "订阅返回的内容不是 UTF-8 文本",
            ),
            (
                Message::SubscriptionInvalidProfile,
                "Subscription profile is invalid",
                "订阅配置无效",
            ),
            (
                Message::SubscriptionNoProxies,
                "Subscription has no proxies or proxy providers",
                "订阅中没有代理或代理提供者",
            ),
            (
                Message::SubscriptionSaveFailed,
                "Could not save the subscription",
                "无法保存订阅",
            ),
            (
                Message::SubscriptionReadFailed,
                "Could not read the saved subscription",
                "无法读取已保存的订阅",
            ),
            (
                Message::SubscriptionRefreshSaveFailed,
                "Could not save the refreshed subscription",
                "无法保存刷新后的订阅",
            ),
            (
                Message::SubscriptionWriteConflict,
                "Subscription is busy or has changed. Please try again.",
                "订阅正忙或已更改，请重试。",
            ),
            (Message::ActiveConnections, "active", "个活动连接"),
            (Message::ActiveTab, "Active", "活动"),
            (Message::ClosedTab, "Closed", "已关闭"),
            (
                Message::NoClosedConnections,
                "No closed connections recorded",
                "尚无已记录的关闭连接",
            ),
            (
                Message::NoClosedConnectionsDetail,
                "Connections observed closing in this session appear here.",
                "当前会话中观察到关闭的连接会显示在这里。",
            ),
            (
                Message::LiveConnectionsUnavailable,
                "Live connections unavailable",
                "无法获取实时连接",
            ),
            (
                Message::LiveConnectionsUnavailableDetail,
                "Waiting for a live connection sample.",
                "正在等待实时连接数据。",
            ),
            (
                Message::NoActiveConnections,
                "No active connections",
                "暂无活动连接",
            ),
            (
                Message::ListenerConnectionsDetail,
                "Traffic handled by the Paw listener appears here.",
                "由 Paw 监听器处理的流量会显示在这里。",
            ),
            (
                Message::NoMatchingConnections,
                "No matching connections",
                "没有匹配的连接",
            ),
            (
                Message::ConnectionFilterDetail,
                "Change or clear the filter. Search destination, policy chain, matched rule, transport, or process when available.",
                "更改或清除筛选条件。可搜索目标地址、策略链、匹配规则、传输协议或已识别的进程。",
            ),
            (
                Message::StartToViewConnections,
                "Apply a profile in Profiles to monitor its live connections.",
                "在配置页应用配置后，即可监控实时连接。",
            ),
            (Message::DestinationColumn, "DESTINATION", "目标地址"),
            (Message::RouteColumn, "ROUTE", "路线"),
            (Message::RuleColumn, "RULE", "规则"),
            (Message::CloseConnection, "Close", "关闭"),
            (
                Message::CloseConnectionAction,
                "Close connection",
                "关闭连接",
            ),
            (Message::ConnectionDetails, "Details", "详情"),
            (Message::CloseDetails, "Close details", "关闭详情"),
            (Message::Transport, "Transport", "传输协议"),
            (Message::UnknownValue, "Unknown", "未知"),
            (
                Message::CurrentSampleTotals,
                "Last reported totals · Active sample",
                "最近报告的总量 · 活动采样",
            ),
            (
                Message::ClosedSampleTotals,
                "Last reported totals · Last sample before closure",
                "最近报告的总量 · 关闭前最后一次采样",
            ),
        ];
        for (key, english, chinese) in cases {
            assert_eq!(Locale::En.message(key), english, "English: {key:?}");
            assert_eq!(Locale::ZhCn.message(key), chinese, "Chinese: {key:?}");
        }
    }

    #[test]
    fn page_catalog_preserves_english_and_translates_chinese() {
        let cases = [
            (Message::ActiveProfile, "Active profile", "当前配置"),
            (Message::Configuration, "Configuration", "配置文件"),
            (Message::ProxyGroups, "Proxy groups", "代理组"),
            (Message::SelectedRoutes, "Selected routes", "已选路线"),
            (Message::Network, "Network", "网络"),
            (Message::MeowEngine, "Meow engine", "Meow 引擎"),
            (Message::ManagedSession, "Managed session", "托管会话"),
            (Message::LocalListener, "Local listener", "本地监听"),
            (Message::SystemProxy, "System proxy", "系统代理"),
            (
                Message::ExistingSystemProxy,
                "Existing system proxy",
                "现有系统代理",
            ),
            (Message::Copy, "Copy", "复制"),
            (Message::ShowDetails, "Show details", "显示详情"),
            (Message::HideDetails, "Hide details", "隐藏详情"),
            (Message::Filter, "Filter", "筛选"),
            (Message::JumpToGroup, "Jump to group", "跳转到代理组"),
            (Message::Providers, "Providers", "提供者"),
            (
                Message::NoCandidateRoutes,
                "This group has no candidate routes.",
                "此组没有候选路线。",
            ),
            (Message::SortDefault, "Sort: Default", "排序：默认"),
            (Message::SortLatency, "Sort: Latency", "排序：延迟"),
            (Message::SortName, "Sort: Name", "排序：名称"),
            (Message::Test, "Test", "测试"),
            (Message::Refresh, "Refresh", "刷新"),
            (
                Message::ProviderNoUsage,
                "No usage information",
                "暂无流量用量信息",
            ),
            (
                Message::ProviderAwaitingUpdate,
                "Awaiting first update",
                "等待首次更新",
            ),
            (Message::ProviderRefreshing, "Refreshing…", "正在刷新…"),
            (
                Message::ProviderRefreshBusy,
                "Another provider is refreshing",
                "另一个代理集合正在刷新",
            ),
            (
                Message::LatencyTestDescription,
                "Latency test · Meow opens this HTTPS URL through the chosen proxy.",
                "延迟测试 · Meow 通过所选代理访问此 HTTPS 地址。",
            ),
            (
                Message::NoMatchingGroups,
                "No matching groups",
                "没有匹配的代理组",
            ),
            (
                Message::TryAnotherRoute,
                "Try another route or group name.",
                "请尝试其他路线或代理组名称。",
            ),
            (Message::NoProxyGroups, "No proxy groups yet", "暂无代理组"),
            (
                Message::StartToViewGroups,
                "Apply a profile in Profiles to view its groups.",
                "在配置页应用配置后，即可查看代理组。",
            ),
            (Message::Route, "route", "条路线"),
            (Message::Routes, "routes", "条路线"),
            (Message::Groups, "groups", "个代理组"),
            (Message::Node, "node", "个节点"),
            (Message::Nodes, "nodes", "个节点"),
            (Message::System, "System", "系统"),
            (
                Message::SystemProxyDescription,
                "Paw only changes the desktop proxy when you explicitly enable it.",
                "只有主动启用时，Paw 才会修改桌面代理。",
            ),
            (
                Message::ProxyDesktopUnsupported,
                "Proxy mode controls are unavailable on this platform.",
                "此平台不支持切换代理模式。",
            ),
            (Message::TunMode, "TUN mode", "TUN 模式"),
            (
                Message::TunDescription,
                "A virtual network interface is not available in this build.",
                "此版本不支持虚拟网络接口。",
            ),
            (
                Message::ListenerDescription,
                "Only apps configured to use Paw are routed through it.",
                "只有配置为使用 Paw 的应用才会通过它连接。",
            ),
            (
                Message::MeowExecutable,
                "Meow executable",
                "Meow 可执行文件",
            ),
            (Message::SettingsReadOnly, "Read-only status", "只读状态"),
            (Message::EngineLocked, "Locked", "已锁定"),
            (Message::Browse, "Browse…", "浏览…"),
            (Message::HideFullPath, "Hide full path", "隐藏完整路径"),
            (Message::ShowFullPath, "Show full path", "显示完整路径"),
            (Message::CopyPath, "Copy path", "复制路径"),
            (Message::TrayBehavior, "Tray behavior", "托盘行为"),
            (
                Message::TrayDescription,
                "Closing the window keeps Paw running when a desktop tray is available.",
                "桌面托盘可用时，关闭窗口后 Paw 继续运行。",
            ),
            (
                Message::ApplicationVersion,
                "Application version",
                "应用版本",
            ),
            (Message::QuitApplication, "Quit application", "退出应用"),
            (
                Message::QuitDescription,
                "Quitting also stops the managed engine.",
                "退出时也会停止托管的引擎。",
            ),
            (Message::QuitPaw, "Quit Meow Paw", "退出 Meow Paw"),
        ];
        for (key, english, chinese) in cases {
            assert_eq!(Locale::En.message(key), english, "English: {key:?}");
            assert_eq!(Locale::ZhCn.message(key), chinese, "Chinese: {key:?}");
            assert_eq!(
                Locale::select(Some("unsupported"), None).message(key),
                english
            );
        }
    }
}
