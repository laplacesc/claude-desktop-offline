use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub enum MsgKey {
    FirewallPreserved,
    FirewallFlagDeprecated,
    AppxDataRemovalWarning,
    ReadOnlyFallbackWarning,
    ProvisionFailedNonFatal,
    SquirrelRemoved,
    SquirrelUninstallTimedOut,
    WebView2MissingTitle,
    WebView2MissingBody,
}

pub fn msg(lang: Language, key: MsgKey) -> &'static str {
    match (lang, key) {
        (Language::ZhCn, MsgKey::FirewallPreserved) => {
            "防火墙规则已原样保留：本工具不维护防火墙规则清单，不会自动删除系统或第三方防火墙规则。"
        }
        (Language::EnUs, MsgKey::FirewallPreserved) => {
            "Existing Windows Firewall rules were preserved: this tool manages no firewall inventory and never auto-deletes firewall rules."
        }
        (Language::ZhCn, MsgKey::FirewallFlagDeprecated) => {
            "收到 --clean-firewall 兼容参数：已跳过删除并保留现有 Windows 防火墙规则（本工具不管理防火墙规则清单）。"
        }
        (Language::EnUs, MsgKey::FirewallFlagDeprecated) => {
            "--clean-firewall compatibility flag received: skipped deletion and preserved existing Windows Firewall rules (unmanaged inventory)."
        }
        (Language::ZhCn, MsgKey::AppxDataRemovalWarning) => {
            "提示：即使未勾选清理用户数据，Windows 在卸载 Appx 应用时仍可能清理系统托管的打包应用沙盒目录。"
        }
        (Language::EnUs, MsgKey::AppxDataRemovalWarning) => {
            "Notice: Windows may still remove system-managed packaged app sandbox data during Appx uninstall even when user data cleanup is unchecked."
        }
        (Language::ZhCn, MsgKey::ReadOnlyFallbackWarning) => {
            "当前程序目录不可写，配置与日志已自动回退到系统临时目录。"
        }
        (Language::EnUs, MsgKey::ReadOnlyFallbackWarning) => {
            "Executable directory is read-only; configuration and logs automatically fell back to the system temp directory."
        }
        (Language::ZhCn, MsgKey::ProvisionFailedNonFatal) => {
            "当前用户安装已成功，但全用户预置失败（不影响当前用户使用）。"
        }
        (Language::EnUs, MsgKey::ProvisionFailedNonFatal) => {
            "Current-user installation succeeded, but machine-wide provisioning failed (current user is unaffected)."
        }
        (Language::ZhCn, MsgKey::SquirrelRemoved) => {
            "已检测到旧版 Squirrel 安装并完成卸载清理。"
        }
        (Language::EnUs, MsgKey::SquirrelRemoved) => {
            "Detected and removed legacy Squirrel installation."
        }
        (Language::ZhCn, MsgKey::SquirrelUninstallTimedOut) => {
            "旧版 Squirrel 卸载程序 Update.exe 未在限定时间内退出，已强制结束并继续卸载。"
        }
        (Language::EnUs, MsgKey::SquirrelUninstallTimedOut) => {
            "Legacy Squirrel Update.exe --uninstall did not exit in time; it was terminated and uninstall continued."
        }
        (Language::ZhCn, MsgKey::WebView2MissingTitle) => "Claude Offline — 缺少 WebView2 Runtime",
        (Language::EnUs, MsgKey::WebView2MissingTitle) => "Claude Offline — WebView2 Runtime Missing",
        (Language::ZhCn, MsgKey::WebView2MissingBody) => {
            "当前 Windows 系统未安装可用的 Microsoft Edge WebView2 Runtime，无法启动图形界面。\n\n请安装 Evergreen WebView2 Runtime，或在命令提示符中使用命令行子命令运行 Claude-Offline.exe（status / download / install / uninstall）。"
        }
        (Language::EnUs, MsgKey::WebView2MissingBody) => {
            "Microsoft Edge WebView2 Runtime is not installed on this Windows machine.\n\nPlease install the Evergreen WebView2 Runtime or run Claude-Offline.exe from a command prompt with CLI subcommands (status / download / install / uninstall)."
        }
    }
}
