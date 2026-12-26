//! "Do not disturb" of Windows itself. It can be read officially, but only changed by the object its own settings use.
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::UI::Notifications::{ToastNotificationManager, ToastNotificationManagerForUser, ToastNotificationMode};

/// The object behind the switch in the settings of Windows. Not documented, but the same since Windows 10.
#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    fn user_selected_profile(&self, id: *mut PWSTR) -> HRESULT;
    fn set_user_selected_profile(&self, id: PCWSTR) -> HRESULT;
}
const SETTINGS: GUID = GUID::from_u128(0xF53321FA_34F8_4B7F_B9A3_361877CB94CF);
const OFF: PCWSTR = w!("Microsoft.QuietHoursProfile.Unrestricted");
const ON: PCWSTR = w!("Microsoft.QuietHoursProfile.PriorityOnly");

fn settings() -> Result<IQuietHoursSettings> {
    unsafe { CoCreateInstance(&SETTINGS, None, CLSCTX_ALL) }
}
/// For looking now and then.
pub struct Quiet(ToastNotificationManagerForUser);
impl Quiet {
    pub fn new() -> Option<Quiet> {
        ToastNotificationManager::GetDefault().ok().map(Quiet)
    }
    /// Whether Windows holds banners back, for whatever reason. `None` where it does not say.
    pub fn on(&self) -> Option<bool> {
        Some(self.0.NotificationMode().ok()? != ToastNotificationMode::Unrestricted)
    }
}
/// What is chosen by hand.
pub fn chosen() -> Result<String> {
    unsafe {
        let mut id = PWSTR::null();
        settings()?.user_selected_profile(&mut id).ok()?;
        let s = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as _));
        Ok(s)
    }
}
pub fn set(on: bool) -> Result<()> {
    unsafe { settings()?.set_user_selected_profile(if on { ON } else { OFF }).ok() }
}
