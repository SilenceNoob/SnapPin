//! The main app login item remains running when unregistered. AppKit tells
//! us whether an otherwise ordinary launch came from the login session.
use super::Status;
use crate::i18n::tr;
use anyhow::{Result, bail, ensure};
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_services::{kAEOpenApplication, keyAELaunchedAsLogInItem, keyAEPropData};
use objc2_foundation::{NSAppleEventManager, NSBundle};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

pub fn launched_at_login() -> bool {
    NSAppleEventManager::sharedAppleEventManager()
        .currentAppleEvent()
        .is_some_and(|event| {
            event.eventID() == kAEOpenApplication
                && event
                    .paramDescriptorForKeyword(keyAEPropData)
                    .is_some_and(|reason| reason.enumCodeValue() == keyAELaunchedAsLogInItem)
        })
}

fn service() -> Result<Retained<SMAppService>> {
    let bundle = NSBundle::mainBundle();
    ensure!(
        bundle
            .bundleIdentifier()
            .is_some_and(|id| id.to_string() == "app.snappin.desktop"),
        tr::login_bundle()
    );
    // SAFETY: SnapPin targets macOS 14+ and is running from its application bundle.
    Ok(unsafe { SMAppService::mainAppService() })
}

fn status(app: &SMAppService) -> Result<Status> {
    // SAFETY: The retained main app service is valid for this call.
    match unsafe { app.status() } {
        SMAppServiceStatus::NotRegistered => Ok(Status::Off),
        SMAppServiceStatus::Enabled => Ok(Status::On),
        SMAppServiceStatus::RequiresApproval => Ok(Status::NeedsApproval),
        _ => bail!(tr::login_bundle()),
    }
}

pub(super) fn inspect() -> Result<Status> {
    autoreleasepool(|_| status(&*service()?))
}

pub(super) fn toggle(expected: &Status) -> Result<()> {
    autoreleasepool(|_| {
        let app = service()?;
        ensure!(status(&app)? == *expected, tr::login_changed());
        // SAFETY: Both operations target only this retained main app service.
        // Never override consent revoked in System Settings.
        let result = unsafe {
            if *expected == Status::Off {
                app.registerAndReturnError()
            } else {
                app.unregisterAndReturnError()
            }
        };
        result.map_err(|e| anyhow::anyhow!("{}", e.localizedDescription()))
    })
}
