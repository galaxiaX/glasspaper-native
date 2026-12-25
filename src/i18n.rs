//! Thai/English interface strings. Calls go through `translate` from the text
//! renderer so every visible label, measurement and wrapped line stays
//! consistent without threading language parameters through the drawing code.

use std::borrow::Cow;

pub fn language_is_thai(setting: &str) -> bool {
    match crate::settings::normalize_language_setting(setting).as_str() {
        "th" => true,
        "en" => false,
        _ => system_prefers_thai(),
    }
}

pub fn contains_thai(s: &str) -> bool {
    s.chars().any(|c| ('\u{0E00}'..='\u{0E7F}').contains(&c))
}

/// Windows' user interface language is Thai (primary language id 0x1E).
pub fn system_prefers_thai() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let lang = unsafe { GetUserDefaultUILanguage() };
    (lang & 0x03FF) == 0x1E
}

fn static_tr(s: &str) -> Option<&'static str> {
    Some(match s {
        "Glasspaper" => "Glasspaper",
        "Classic" => "คลาสสิก",
        "Glass card" => "การ์ดแก้ว",
        "Tiles" => "ช่องเวลา",
        "Split" => "แยกสองฝั่ง",
        "Day focus" => "โฟกัสวัน",
        "Compact bar" => "แถบกะทัดรัด",
        "Outline" => "กรอบเส้น",
        "Wallpaper Engine" => "Wallpaper Engine",
        "Wallpapers, quietly." => "วอลเปเปอร์ เรียบง่าย",
        "Displays" => "จอภาพ",
        "Clock" => "นาฬิกา",
        "Profiles" => "โปรไฟล์",
        "General" => "ทั่วไป",
        "Clock is live" => "นาฬิกาทำงานอยู่",
        "Clock is off" => "นาฬิกาปิดอยู่",
        "Not on desktop yet" => "ยังไม่แสดงบนเดสก์ท็อป",
        "Turn on the clock for a display in Displays." => "เปิดนาฬิกาให้จอในหน้าจอภาพก่อน",
        "Every second" => "ทุกวินาที",
        "Every minute" => "ทุกนาที",
        "Profile" => "โปรไฟล์",
        "Refresh" => "รีเฟรช",
        "Closing this window keeps" => "การปิดหน้าต่างนี้จะเก็บ",
        "Glasspaper in the system tray." => "Glasspaper ไว้ในถาดระบบ",
        "Not saved" => "ยังไม่บันทึก",
        "Active" => "ใช้งานอยู่",
        "No wallpaper" => "ไม่มีวอลเปเปอร์",
        "No display to preview" => "ไม่มีจอให้ดูตัวอย่าง",
        "No active displays found" => "ไม่พบจอที่ใช้งานอยู่",
        "Reconnect a screen, then reopen Glasspaper from the tray." => "เชื่อมต่อจออีกครั้ง แล้วเปิด Glasspaper จากถาดระบบ",
        "Drop an image here" => "วางรูปภาพที่นี่",
        "Drop an image from Explorer straight onto a display tile above, or choose a file here." => "ลากรูปจาก Explorer มาวางบนการ์ดจอด้านบน หรือเลือกไฟล์จากปุ่มด้านล่าง",
        "JPG, PNG, WebP, BMP, GIF or TIFF." => "รองรับ JPG, PNG, WebP, BMP, GIF และ TIFF",
        "No image chosen for this display" => "ยังไม่ได้เลือกรูปสำหรับจอนี้",
        "Drop image to set wallpaper for " => "วางรูปเพื่อตั้งวอลเปเปอร์ให้ ",
        "Arrangement" => "การจัดวาง",
        "Your desktop at a glance" => "ภาพรวมเดสก์ท็อปของคุณ",
        "Reset layout" => "รีเซ็ตการจัดวาง",
        "Drag to rearrange this preview. Windows display settings stay" => "ลากเพื่อจัดเรียงตัวอย่างนี้ โดยการตั้งค่าจอของ Windows",
        "untouched." => "จะไม่ถูกเปลี่ยน",
        "Give each screen its own view. Use a photo, a solid colour or a gradient, drop on" => "กำหนดพื้นหลังแยกแต่ละจอ เลือกรูป สีทึบ หรือไล่สี และลากรูปมาวาง",
        "image straight onto a display, and decide where the clock lives." => "บนการ์ดจอได้โดยตรง แล้วเลือกว่าจะให้ Clock อยู่ตรงไหน",
        "No background chosen yet. Drop an image here, or pick a colour or gradient below." => "ยังไม่มีพื้นหลัง ลากรูปมาวางที่นี่ หรือเลือกสีหรือไล่สีด้านล่าง",
        "Background for " => "พื้นหลังของ ",
        "Pick what sits behind your icons" => "เลือกสิ่งที่อยู่ด้านหลังไอคอน",
        "Image" => "รูปภาพ",
        "Solid colour" => "สีทึบ",
        "Gradient" => "ไล่สี",
        "Clear" => "ล้าง",
        "Choose image" => "เลือกรูปภาพ",
        "Restore original" => "คืนวอลเปเปอร์เดิม",
        "Image fit" => "การจัดขนาดรูป",
        "Fill" => "เต็มจอ",
        "Fit" => "พอดีจอ",
        "Center" => "กึ่งกลาง",
        "Stretch" => "ยืดเต็มจอ",
        "Colour" => "สี",
        "Pick a swatch or a custom colour" => "เลือกสีจากตัวอย่างหรือกำหนดเอง",
        "From" => "จาก",
        "To" => "ถึง",
        "Angle" => "มุม",
        "Selected display" => "จอที่เลือก",
        "Primary" => "จอหลัก",
        "Clock on this display" => "นาฬิกาบนจอนี้",
        "Show the desktop clock" => "แสดงนาฬิกาบนเดสก์ท็อป",
        "Frameless, click-through and drawn behind desktop icons." => "ไร้ขอบ คลิกทะลุ และอยู่ด้านหลังไอคอนเดสก์ท็อป",
        "Open clock settings" => "เปิดตั้งค่านาฬิกา",
        "Save current setup" => "บันทึกชุดปัจจุบัน",
        "Rename profile" => "เปลี่ยนชื่อโปรไฟล์",
        "Give this look a name. It captures wallpapers, per-display backgrounds and the clock style." => "ตั้งชื่อชุดนี้ ระบบจะบันทึกวอลเปเปอร์ พื้นหลังแยกจอ และสไตล์นาฬิกา",
        "Choose a new name for this profile." => "เลือกชื่อใหม่ให้โปรไฟล์นี้",
        "e.g. Late night" => "เช่น กลางคืน",
        "Save profile" => "บันทึกโปรไฟล์",
        "Rename" => "เปลี่ยนชื่อ",
        "Cancel" => "ยกเลิก",
        "Delete profile?" => "ลบโปรไฟล์นี้?",
        "Delete" => "ลบ",
        "Choose a font" => "เลือกฟอนต์",
        "Search fonts" => "ค้นหาฟอนต์",
        "No fonts match that search." => "ไม่พบฟอนต์ที่ค้นหา",
        "Clock is off for this display. Turn it on, then fine-tune the layout, type, colour and placement." => "นาฬิกาปิดอยู่สำหรับจอนี้ เปิดนาฬิกาก่อน แล้วจึงปรับรูปแบบ ตัวอักษร สี และตำแหน่ง",
        "Display layout updated." => "อัปเดตผังจอแล้ว",
        "Could not save the preview layout: " => "บันทึกผังตัวอย่างไม่สำเร็จ: ",
        "No display selected." => "ยังไม่ได้เลือกจอ",
        "Preview layout reset to match Windows." => "รีเซ็ตตัวอย่างให้ตรงกับ Windows แล้ว",
        "Choose a wallpaper image" => "เลือกรูปวอลเปเปอร์",
        "Images" => "รูปภาพ",
        "Image fit updated." => "อัปเดตการจัดขนาดรูปแล้ว",
        "Wallpaper Engine look applied." => "ใช้สไตล์ Wallpaper Engine แล้ว",
        "Profile updated." => "อัปเดตโปรไฟล์แล้ว",
        "Launch at startup enabled." => "เปิดใช้การเริ่มพร้อม Windows แล้ว",
        "Launch at startup disabled." => "ปิดการเริ่มพร้อม Windows แล้ว",
        "Clock will hide in fullscreen apps." => "นาฬิกาจะซ่อนเมื่อแอปเต็มจอ",
        "Clock will stay visible in fullscreen apps." => "นาฬิกาจะยังแสดงในแอปเต็มจอ",
        "Export Glasspaper setup" => "ส่งออกชุดการตั้งค่า Glasspaper",
        "Glasspaper setup" => "ชุดการตั้งค่า Glasspaper",
        "Setup exported." => "ส่งออกการตั้งค่าแล้ว",
        "Import Glasspaper setup" => "นำเข้าชุดการตั้งค่า Glasspaper",
        "Setup imported." => "นำเข้าการตั้งค่าแล้ว",
        "Profile renamed." => "เปลี่ยนชื่อโปรไฟล์แล้ว",
        "Profile deleted." => "ลบโปรไฟล์แล้ว",
        "Fullscreen clock" => "นาฬิกาเต็มจอ",
        "Live preview" => "ตัวอย่างสด",
        "Drag the clock to place it" => "ลากนาฬิกาเพื่อวางตำแหน่ง",
        "Position on " => "ตำแหน่งบน ",
        "Top left" => "บนซ้าย",
        "Top right" => "บนขวา",
        "Bottom left" => "ล่างซ้าย",
        "Bottom right" => "ล่างขวา",
        "Layout" => "เลย์เอาต์",
        "Time" => "เวลา",
        "Hour format" => "รูปแบบชั่วโมง",
        "12-hour" => "12 ชั่วโมง",
        "24-hour" => "24 ชั่วโมง",
        "Show seconds" => "แสดงวินาที",
        "AM / PM" => "AM / PM",
        "Show date" => "แสดงวันที่",
        "Leading zero" => "เติมศูนย์นำหน้า",
        "Type" => "ตัวอักษร",
        "Font" => "ฟอนต์",
        "Weight" => "น้ำหนัก",
        "Size" => "ขนาด",
        "Text colour" => "สีตัวอักษร",
        "Opacity" => "ความโปร่งใส",
        "Drawn natively with Direct2D. It repaints once a minute, or once a second when" => "วาดด้วย Direct2D แบบเนทีฟ รีเฟรชทุกนาที หรือทุกวินาทีเมื่อ",
        "seconds are on, and stays click-through on your desktop." => "เปิดแสดงวินาที และคลิกทะเลาะผ่านบนเดสก์ท็อป",
        "Save a complete look, wallpapers and clock included, then switch whenever the" => "บันทึกชุดหน้าตาทั้งวอลเปเปอร์และนาฬิกา แล้วสลับได้ทุกเมื่อ",
        "mood changes." => "เมื่ออยากเปลี่ยนบรรยากาศ",
        "Apply" => "ใช้",
        "Update" => "อัปเดต",
        "Save another look" => "บันทึกชุดหน้าตาอีกชุด",
        "Capture the current wallpapers and" => "บันทึกวอลเปเปอร์และ",
        "clock style as a new profile." => "สไตล์นาฬิกาปัจจุบันเป็นโปรไฟล์ใหม่",
        "Startup, migration from Wallpaper Engine, and where your setup lives." => "การเริ่มทำงาน การย้ายค่าจาก Wallpaper Engine และตำแหน่งไฟล์ตั้งค่า",
        "Launch at startup" => "เริ่มพร้อม Windows",
        "Start Glasspaper quietly in the system tray when you sign in to Windows. No window" => "เปิด Glasspaper เงียบ ๆ ในถาดระบบเมื่อคุณเข้าสู่ Windows โดยไม่เปิดหน้าต่าง",
        "opens, the wallpaper and clock simply appear." => "วอลเปเปอร์และนาฬิกาจะปรากฏขึ้นเอง",
        "Hide the clock in fullscreen apps" => "ซ่อนนาฬิกาในแอปเต็มจอ",
        "When a game, video or presentation covers a display, its desktop clock steps out of" => "เมื่อเกม วิดีโอ หรือพรีเซนเทชันเต็มจอ นาฬิกาจะหลบออกไป",
        "the way until you leave fullscreen." => "จนกว่าคุณจะออกจากโหมดเต็มจอ",
        "Import from Wallpaper Engine" => "นำเข้าจาก Wallpaper Engine",
        "Reads Wallpaper Engine's config without changing it. Local image wallpapers come" => "อ่านค่าจาก Wallpaper Engine โดยไม่แก้ไข รูปวอลเปเปอร์ในเครื่องจะถูกนำมา",
        "across; displays using HTML web wallpapers get the native Glasspaper clock." => "จอที่ใช้เว็บวอลเปเปอร์จะได้นาฬิกา Glasspaper แบบเนทีฟแทน",
        "Import setup" => "นำเข้าการตั้งค่า",
        "Your setup" => "การตั้งค่าของคุณ",
        "Settings are saved automatically as JSON. Wallpaper Engine, Steam and your" => "บันทึกการตั้งค่าอัตโนมัติเป็น JSON โดยไม่แก้ไข Wallpaper Engine, Steam",
        "pictures are never modified." => "หรือไฟล์รูปภาพของคุณ",
        "Open folder" => "เปิดโฟลเดอร์",
        "Backup and restore" => "สำรองและกู้คืน",
        "Export your wallpapers, clock style and profiles as one JSON file, then import it on" => "ส่งออกวอลเปเปอร์ สไตล์นาฬิกา และโปรไฟล์เป็นไฟล์ JSON เดียว แล้วนำเข้า",
        "this or another PC. Original wallpapers and the startup entry stay machine-local." => "บนเครื่องนี้หรือเครื่องอื่น วอลเปเปอร์เดิมและการเริ่มพร้อม Windows จะไม่ถูกย้าย",
        "Import backup" => "นำเข้าข้อมูลสำรอง",
        "Export backup" => "ส่งออกข้อมูลสำรอง",
        "A lightweight Windows desktop layer. Static wallpapers through the Windows" => "เลเยอร์เดสก์ท็อป Windows ขนาดเล็ก ตั้งวอลเปเปอร์ผ่านระบบวอลเปเปอร์",
        "wallpaper service, clock drawn with Direct2D and DirectWrite. No browser engine" => "ของ Windows และวาดนาฬิกาด้วย Direct2D กับ DirectWrite โดยไม่มีเอนจินเบราว์เซอร์",
        "behind your wallpaper or clock." => "อยู่เบื้องหลังวอลเปเปอร์หรือนาฬิกา",
        "Once per second" => "ทุกวินาที",
        "Once per minute" => "ทุกนาที",
        "Close button" => "ปุ่มปิด",
        "Hides to system tray" => "ซ่อนไปที่ถาดระบบ",
        "Clock rendering" => "การวาดนาฬิกา",
        "Wallpaper API" => "API วอลเปเปอร์",
        "Clock repaint" => "รอบรีเฟรชนาฬิกา",
        "Active profile" => "โปรไฟล์ที่ใช้",
        "Installed fonts" => "ฟอนต์ในเครื่อง",
        "Auto" => "อัตโนมัติ",
        "Language" => "ภาษา",
        "Interface language" => "ภาษาของอินเทอร์เฟซ",
        "Close settings and keep running in the tray" => "ปิดการตั้งค่าและทำงานต่อในถาดระบบ",
        "Minimise" => "ย่อหน้าต่าง",
        "Maximise or restore" => "ขยายหรือคืนขนาดหน้าต่าง",
        "Displays tab" => "แท็บจอภาพ",
        "Clock tab" => "แท็บนาฬิกา",
        "Profiles tab" => "แท็บโปรไฟล์",
        "General tab" => "แท็บทั่วไป",
        "Background: image" => "พื้นหลัง: รูปภาพ",
        "Background: solid colour" => "พื้นหลัง: สีทึบ",
        "Background: gradient" => "พื้นหลัง: ไล่สี",
        "Custom solid colour" => "เลือกสีทึบเอง",
        "Gradient start colour" => "สีเริ่มต้นของไล่สี",
        "Gradient end colour" => "สีสิ้นสุดของไล่สี",
        "Gradient angle" => "มุมไล่สี",
        "Clock font size" => "ขนาดตัวอักษรนาฬิกา",
        "Clock opacity" => "ความโปร่งใสนาฬิกา",
        "Show AM or PM" => "แสดง AM หรือ PM",
        "Custom clock colour" => "เลือกสีนาฬิกาเอง",
        "Delete profile" => "ลบโปรไฟล์",
        "Follows Windows. Applies to the settings window immediately." => "ตามภาษาของ Windows และมีผลกับหน้าตั้งค่าทันที",
        "Follows Windows and applies to this window immediately." => "ตามภาษา Windows และมีผลกับหน้าต่างนี้ทันที",
        _ => return None,
    })
}

fn translate_preset(name: &str) -> String {
    match name {
        "Ink" => "หมึก",
        "Slate" => "หินชนวน",
        "Forest" => "ป่า",
        "Wine" => "ไวน์",
        "Teal" => "เขียวมรกต",
        "Sky" => "ท้องฟ้า",
        "Sand" => "ทราย",
        "Paper" => "กระดาษ",
        "Midnight" => "เที่ยงคืน",
        "Ocean" => "มหาสมุทร",
        "Aurora" => "แสงเหนือ",
        "Dusk" => "พลบค่ำ",
        "Ember" => "ถ่านไฟ",
        "Sunset" => "อาทิตย์ตก",
        "Blossom" => "ดอกไม้บาน",
        "Sage" => "เสจ",
        "Frost" => "น้ำค้างแข็ง",
        "Warm" => "อบอุ่น",
        "Mint" => "มินต์",
        "Rose" => "กุหลาบ",
        "Lilac" => "ไลแลค",
        other => other,
    }.to_string()
}

fn and_list(s: &str) -> String {
    s.replace(" and ", " และ ")
}

fn translate_clock_fragment(piece: &str) -> String {
    if let Some(p) = static_tr(piece) {
        return p.to_string();
    }
    if piece.contains("image") || piece.contains("colour") {
        return piece
            .replace(" images", " ภาพ")
            .replace(" image", " ภาพ")
            .replace(" colours", " สี")
            .replace(" colour", " สี")
            .replace("no background", "ไม่มีพื้นหลัง");
    }
    if piece == "with seconds" {
        return "พร้อมวินาที".to_string();
    }
    if let Some((count, rest)) = piece.split_once(' ') {
        if count.chars().all(|c| c.is_ascii_digit()) && rest == "images" {
            return format!("{} ภาพ", count);
        }
    }
    if let Some(rest) = piece.strip_prefix("12-hour") {
        return format!("12 ชั่วโมง{}", translate_clock_fragment_rest(rest));
    }
    if let Some(rest) = piece.strip_prefix("24-hour") {
        return format!("24 ชั่วโมง{}", translate_clock_fragment_rest(rest));
    }
    if let Some(rest) = piece.strip_prefix("clock on ") {
        return format!("นาฬิกาเปิด {}", and_list(rest));
    }
    if piece == "clock off" {
        return "นาฬิกาปิด".to_string();
    }
    if piece == "no background" {
        return "ไม่มีพื้นหลัง".to_string();
    }
    if let Some(rest) = piece.strip_suffix(" images") {
        return format!("{} ภาพ", rest);
    }
    if let Some(rest) = piece.strip_suffix(" image") {
        return format!("{} ภาพ", rest);
    }
    if let Some(rest) = piece.strip_suffix(" colours") {
        return format!("{} สี", rest);
    }
    if let Some(rest) = piece.strip_suffix(" colour") {
        return format!("{} สี", rest);
    }
    if let Some(rest) = piece.strip_prefix("with ") {
        return format!("พร้อม{}", rest);
    }
    let _ = translate_preset(piece);
    piece.to_string()
}

fn translate_clock_fragment_rest(rest: &str) -> String {
    if rest.is_empty() {
        return String::new();
    }
    let rest = rest.trim();
    if rest == "with seconds" {
        " พร้อมวินาที".to_string()
    } else if let Some(r) = rest.strip_prefix("with ") {
        format!(" พร้อม{}", r)
    } else {
        format!(" {}", rest)
    }
}

fn dynamic_tr(s: &str) -> Option<String> {
    if let Some(rest) = s.strip_prefix("Background for ") {
        return Some(format!("พื้นหลังของ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Display ") {
        return Some(format!("จอ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Desktop clock on ") {
        return Some(format!("นาฬิกาเดสก์ท็อปบน {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Open clock settings for ") {
        return Some(format!("เปิดตั้งค่านาฬิกาสำหรับ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Preview clock on ") {
        return Some(format!("ดูตัวอย่างนาฬิกาบน {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Choose image for ") {
        return Some(format!("เลือกรูปสำหรับ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Clear background for ") {
        return Some(format!("ล้างพื้นหลังของ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Restore original wallpaper for ") {
        return Some(format!("คืนวอลเปเปอร์เดิมของ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Drawn natively on ") {
        if let Some(inner) = rest.strip_suffix('.') {
            return Some(format!("วาดด้วยเนทีฟบน {}", and_list(inner)));
        }
    }
    if let Some(rest) = s.strip_prefix("Shown on ") {
        if let Some(inner) = rest.strip_suffix('.') {
            return Some(format!("แสดงบน {}", and_list(inner)));
        }
    }
    if let Some(rest) = s.strip_prefix("Preview only on ") {
        if let Some((a, b)) = rest.split_once(". The clock is on for ") {
            if let Some(b) = b.strip_suffix('.') {
                return Some(format!("แสดงตัวอย่างเฉพาะบน {} นาฬิกาเปิดอยู่ที่ {}", a, and_list(b)));
            }
        }
    }
    if let Some(rest) = s.strip_prefix("Position on ") {
        return Some(format!("ตำแหน่งบน {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Saved ") {
        if let Some(inner) = rest.strip_prefix('"').and_then(|x| x.strip_suffix("\".")) {
            return Some(format!("บันทึก \"{}\" แล้ว", inner));
        }
        if let Some(inner) = rest.strip_prefix('“').and_then(|x| x.strip_suffix("”.")) {
            return Some(format!("บันทึก “{}” แล้ว", inner));
        }
    }
    if let Some(rest) = s.strip_prefix("Wallpaper set for ") {
        if let Some(inner) = rest.strip_suffix('.') {
            return Some(format!("ตั้งวอลเปเปอร์ให้ {} แล้ว", inner));
        }
    }
    if let Some(rest) = s.strip_prefix("Display layout updated with ") {
        if let Some(n) = rest.strip_suffix(" warning(s).") {
            return Some(format!("อัปเดตผังจอแล้ว มีคำเตือน {} รายการ", n));
        }
    }
    if let Some(rest) = s.strip_prefix("Could not save the preview layout: ") {
        return Some(format!("บันทึกผังตัวอย่างไม่สำเร็จ: {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Solid colour ") {
        return Some(format!("สีทึบ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Drop image to set wallpaper for ") {
        return Some(format!("วางรูปเพื่อตั้งวอลเปเปอร์ให้ {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Generate ") {
        return Some(format!("สร้าง {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Image fit for ") {
        if let Some((m, fit)) = rest.split_once(": ") {
            let fit_th = static_tr(fit).unwrap_or(fit);
            return Some(format!("การจัดขนาดรูปของ {}: {}", m, fit_th));
        }
    }
    if let Some(rest) = s.strip_prefix("Gradient preset ") {
        return Some(format!("ไล่สี {}", translate_preset(rest)));
    }
    if let Some(rest) = s.strip_prefix("Clock template: ") {
        return Some(format!("รูปแบบนาฬิกา: {}", static_tr(rest).unwrap_or(rest)));
    }
    if let Some(rest) = s.strip_prefix("Clock colour: ") {
        return Some(format!("สีนาฬิกา: {}", translate_preset(rest)));
    }
    if let Some(rest) = s.strip_prefix("Font weight: ") {
        let w = match rest {
            "Light" => "บาง",
            "Regular" => "ปกติ",
            "Medium" => "กลาง",
            "Bold" => "หนา",
            other => other,
        };
        return Some(format!("น้ำหนักตัวอักษร: {}", w));
    }
    if let Some(rest) = s.strip_prefix("Font: ") {
        return Some(format!("ฟอนต์: {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Apply profile: ") {
        return Some(format!("ใช้โปรไฟล์: {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Update profile: ") {
        return Some(format!("อัปเดตโปรไฟล์: {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Delete profile: ") {
        return Some(format!("ลบโปรไฟล์: {}", rest));
    }
    if let Some(rest) = s.strip_prefix("Rename profile: ") {
        return Some(format!("เปลี่ยนชื่อโปรไฟล์: {}", rest));
    }
    if let Some(p) = s.strip_suffix(" layout selected.") {
        return Some(format!("เลือกรูปแบบ {} แล้ว", static_tr(p).unwrap_or(p)));
    }
    if let Some(p) = s.strip_suffix(" gradient") {
        return Some(format!("ไล่สี{}", translate_preset(p.trim())));
    }
    if let Some((name, tail)) = s.split_once(" gradient • ") {
        let mut t = tail.replace(" → ", " ไป ");
        t = t.replace("•", "•");
        return Some(format!("{} ไล่สี • {}", translate_preset(name), t));
    }
    if let Some(rest) = s.strip_suffix(" connected") {
        if let Some(n) = rest.split_whitespace().next().filter(|n| n.chars().all(|c| c.is_ascii_digit())) {
            return Some(format!("เชื่อมต่อ {} จอ", n));
        }
    }
    if let Some(rest) = s.strip_suffix("% scale") {
        if let Some((dims, pct)) = rest.rsplit_once(", ") {
            return Some(format!("{} สเกล {}%", dims, pct));
        }
    }
    if let Some(rest) = s.strip_suffix(" families") {
        if rest.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("{} ฟอนต์", rest));
        }
    }
    if let Some(rest) = s.strip_prefix("clock on ") {
        return Some(format!("นาฬิกาเปิด {}", and_list(rest)));
    }
    if s == "no background" || s == "clock off" || s == "with seconds" {
        return Some(match s {
            "no background" => "ไม่มีพื้นหลัง".to_string(),
            "clock off" => "นาฬิกาปิด".to_string(),
            _ => "พร้อมวินาที".to_string(),
        });
    }
    if s.starts_with("12-hour")
        || s.starts_with("24-hour")
        || s.starts_with("clock on ")
        || s.starts_with("no background")
        || s.starts_with("clock off")
        || s.contains(" image")
        || s.contains(" colour")
    {
        let pieces: Vec<String> = s.split(", ").map(translate_clock_fragment).collect();
        return Some(pieces.join(", "));
    }
    None
}

/// Translate one visible UI string when Thai is active. Strings without a
/// translation (monitor names, font names, file paths and version strings)
/// pass through untouched.
pub fn translate(text: &str) -> Cow<'_, str> {
    if let Some(t) = static_tr(text) {
        return Cow::Borrowed(t);
    }
    if let Some(t) = dynamic_tr(text) {
        return Cow::Owned(t);
    }
    Cow::Borrowed(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_labels_translate_and_unknown_text_passes_through() {
        assert_eq!(translate("Displays"), "จอภาพ");
        assert_eq!(translate("Clock is live"), "นาฬิกาทำงานอยู่");
        assert_eq!(translate("Arial"), "Arial");
        assert!(contains_thai(translate("Displays").as_ref()));
    }

    #[test]
    fn dynamic_monitor_and_profile_messages_translate() {
        assert_eq!(translate("Background for Dell"), "พื้นหลังของ Dell");
        assert_eq!(translate("Wallpaper set for MSI."), "ตั้งวอลเปเปอร์ให้ MSI แล้ว");
        assert_eq!(translate("Drawn natively on MSI and Dell."), "วาดด้วยเนทีฟบน MSI และ Dell");
        assert_eq!(translate("Shown on MSI."), "แสดงบน MSI");
        assert_eq!(translate("3 displays connected"), "เชื่อมต่อ 3 จอ");
        assert_eq!(translate("2 images + 1 colour, clock on MSI, 24-hour with seconds, Glass card, Arial, 150 px").as_ref(),
                   "2 ภาพ + 1 สี, นาฬิกาเปิด MSI, 24 ชั่วโมง พร้อมวินาที, การ์ดแก้ว, Arial, 150 px");
    }
}
