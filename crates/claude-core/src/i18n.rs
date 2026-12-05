use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en-US")]
    EnUs,
}

impl Default for Language {
    fn default() -> Self {
        Self::ZhCn
    }
}

impl Language {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh_cn" | "cn" => Some(Self::ZhCn),
            "en" | "en-us" | "en_us" => Some(Self::EnUs),
            _ => None,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MsgKey {
    FirewallPreserved,
    FirewallFlagDeprecated,
    AppxDataRemovalWarning,
    ReadOnlyFallbackWarning,
    ProvisionFailedNonFatal,
    SquirrelRemoved,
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
    }
}
