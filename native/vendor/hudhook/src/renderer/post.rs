//! TOWER_PATCH (POST): one full-screen pass between the finished game image and imgui (DX12 only).
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::{
    ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource, D3D12_CPU_DESCRIPTOR_HANDLE,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

use crate::renderer::hdr::Signal;

/// What a pass gets on every present. `target` is in the RENDER_TARGET state and must be left in it;
/// descriptor heaps, root signature, pipeline, viewport and scissors may be changed freely.
pub struct Frame<'a> {
    /// The game's device
    pub device: &'a ID3D12Device,
    /// The open command list, executed on the game's queue right before Present
    pub list: &'a ID3D12GraphicsCommandList,
    /// The current back buffer
    pub target: &'a ID3D12Resource,
    /// Render target view of `target`, valid while recording
    pub view: D3D12_CPU_DESCRIPTOR_HANDLE,
    /// Format of `view`
    pub format: DXGI_FORMAT,
    /// SDR or HDR: how to read and write `target`
    pub signal: Signal,
}

static PASS: OnceLock<fn(&Frame)> = OnceLock::new();

/// Install the pass; only the first call counts
pub fn set(pass: fn(&Frame)) {
    let _ = PASS.set(pass);
}

pub(crate) fn run(frame: &Frame) {
    if let Some(pass) = PASS.get() {
        pass(frame);
    }
}
