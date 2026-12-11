//! 插件图片（`register_image`）的贴图：每帧在渲染线程上传几张，界面按序号取用。
//! 奖励卡、构筑面板走 `reward_ui::Panel::icon`：编号 `BASE + 序号` 直接查这里；职业卡用 `cover` 画立绘。
use hudhook::{RenderContext, imgui::{DrawListMut, ImColor32, TextureId}};
use std::sync::Mutex;

/// 插件图片的图标编号起点（远离 scene-assets/reward-icons 的文件编号）
pub const BASE: u32 = 0xF000_0000;
/// 每帧最多上传几张，避免插件一次注册很多大图时卡一帧
const PER_FRAME: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {Pending, Ready(usize, u32, u32), Failed}

static SLOTS: Mutex<Vec<Slot>> = Mutex::new(Vec::new());

/// 渲染器重建时贴图全部失效：清空后按需重新上传
pub fn reset() {
    if let Ok(mut slots) = SLOTS.lock() {slots.clear();}
}

/// 渲染线程每帧调用：给新注册的图片排队，上传最多 PER_FRAME 张
pub fn upload(renderer: &mut dyn RenderContext) {
    let count = crate::plugin_host::image_count();
    let todo: Vec<usize> = {
        let Ok(mut slots) = SLOTS.lock() else {return;};
        if slots.len() < count {slots.resize(count, Slot::Pending);}
        slots.iter().enumerate().filter(|(_, s)| **s == Slot::Pending).map(|(i, _)| i).take(PER_FRAME).collect()
    };
    for index in todo {
        let slot = match crate::plugin_host::image(index) {
            Some((w, h, rgba)) => match renderer.load_texture(&rgba, w, h) {
                Ok(id) => Slot::Ready(id.id(), w, h),
                Err(e) => {crate::log(format!("PLUGIN_ART upload failed index={index}: {e:?}"));Slot::Failed},
            },
            None => Slot::Failed,
        };
        if let Ok(mut slots) = SLOTS.lock() && let Some(s) = slots.get_mut(index) {*s = slot;}
    }
}

/// 第 `index` 张插件图片的贴图；还没上传完返回 None（界面这一帧先画占位）
pub fn texture(index: usize) -> Option<TextureId> {
    ready(index).map(|(id, _, _)| id)
}

fn ready(index: usize) -> Option<(TextureId, u32, u32)> {
    match SLOTS.lock().ok()?.get(index)? {
        Slot::Ready(id, w, h) => Some((TextureId::new(*id), *w, *h)),
        _ => None,
    }
}

/// 图标编号 → 贴图：只认 `BASE` 起的插件编号
pub fn icon(id: u32) -> Option<TextureId> {
    id.checked_sub(BASE).and_then(|i| texture(i as usize))
}

/// 按目标区域裁切铺满（宽了裁上下、窄了裁左右，竖向偏上保留人物头部），`zoom` 大于 1 时向中心推近；与职业插画同一套裁法
pub fn cover(draw: &DrawListMut<'_>, index: usize, min: [f32; 2], max: [f32; 2], light: u8, zoom: f32) -> bool {
    let Some((id, w, h)) = ready(index) else {return false;};
    let (uv_min, uv_max) = cover_uv(w as f32 / h as f32, (max[0] - min[0]) / (max[1] - min[1]).max(1.0), zoom);
    draw.add_image(id, min, max).uv_min(uv_min).uv_max(uv_max).col(ImColor32::from_rgba(light, light, light, 255)).build();
    true
}

fn cover_uv(image_aspect: f32, target_aspect: f32, zoom: f32) -> ([f32; 2], [f32; 2]) {
    // 图片里取一块与目标同宽高比的区域（以图片宽高为 1）
    let (mut w, mut h) = if target_aspect >= image_aspect {(1.0, image_aspect / target_aspect)} else {(target_aspect / image_aspect, 1.0)};
    let zoom = zoom.max(1.0);
    w /= zoom;
    h /= zoom;
    let (u, v) = ((1.0 - w) * 0.5, (1.0 - h) * 0.3);
    ([u, v], [u + w, v + h])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_keeps_aspect_and_stays_inside_the_image() {
        for (image, target, zoom) in [(1.0, 236.0 / 210.0, 1.0), (1.5, 0.5, 1.0), (0.5, 2.0, 1.3), (1.0, 1.0, 1.0)] {
            let ([u0, v0], [u1, v1]) = cover_uv(image, target, zoom);
            assert!(u0 >= 0.0 && v0 >= 0.0 && u1 <= 1.0 + 1e-6 && v1 <= 1.0 + 1e-6, "{image} {target}");
            // 取出的区域换算成像素后宽高比等于目标
            let aspect = (u1 - u0) * image / (v1 - v0);
            assert!((aspect - target).abs() < 1e-4, "{image} {target} {aspect}");
        }
        assert_eq!(icon(BASE - 1), None);
    }
}
