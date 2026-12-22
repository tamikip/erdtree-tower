pub(crate) fn trial_point(data: &mut [u8; 0x110], end: [f32; 3]) {
    let address = POINT_TARGET.load(Ordering::Acquire);
    if address == 0 {
        return;
    }
    let point = [end[0], end[1], end[2], 1.];
    let target: PointTarget = unsafe { std::mem::transmute(address) };
    unsafe { target(data.as_mut_ptr().add(0xb0), &point) };
}
