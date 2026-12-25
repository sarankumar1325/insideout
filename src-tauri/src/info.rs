//! Facts about this Mac that never change.
use crate::sys::{self, iokit};
use crate::types::StaticInfo;
use core_foundation::base::TCFType;
use core_foundation::string::CFString;

fn marketing_model() -> Option<String> {
    let matching = core_foundation::dictionary::CFDictionary::from_CFType_pairs(&[(CFString::new("IONameMatch"), CFString::new("product").as_CFType())]);
    let product = iokit::services_matching(matching)?.next()?;
    let data = product.prop("product-name")?;
    let bytes = iokit::data(&data)?;
    let name = String::from_utf8_lossy(bytes.bytes()).trim_end_matches('\0').to_string();
    let short = name.split(" (").next().unwrap_or(&name).to_string();
    (!short.is_empty()).then_some(short)
}

pub fn static_info(data_dir: &std::path::Path, has_fans: bool) -> StaticInfo {
    let int = |n: &str| sys::sysctl_value::<u32>(n).unwrap_or(0);
    let cores_total = int("hw.physicalcpu");
    let cores_perf = sys::sysctl_value::<u32>("hw.perflevel0.physicalcpu").unwrap_or(cores_total);
    StaticInfo {
        chip: sys::sysctl_string("machdep.cpu.brand_string").unwrap_or_default(),
        model: marketing_model().or_else(|| sys::sysctl_string("hw.model")).unwrap_or_default(),
        os_version: sys::sysctl_string("kern.osproductversion").unwrap_or_default(),
        cores_total,
        cores_perf,
        cores_eff: cores_total.saturating_sub(cores_perf),
        gpu_cores: crate::sample::devices::gpu().cores,
        memory_total: sys::sysctl_value("hw.memsize").unwrap_or(0),
        has_fans,
        app_version: env!("CARGO_PKG_VERSION").into(),
        data_dir: data_dir.to_string_lossy().into_owned(),
    }
}
