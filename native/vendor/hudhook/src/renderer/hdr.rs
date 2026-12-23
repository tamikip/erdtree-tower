//! TOWER_PATCH (HDR): which signal the game's back buffer carries, and drawing the UI on an HDR one.
//!
//! In SDR the UI blends straight onto the back buffer. An HDR10 back buffer has the same 10-bit format but holds
//! PQ codes, where plain UI colours would come out up to 10000 nits; so the UI goes to its own layer first and is
//! then composited once, blending the way it does in SDR.
use std::sync::atomic::{AtomicU8, Ordering};

use windows::core::Result;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// HLSL helpers shared with the full-screen passes: `signal_in`, `signal_out`, `plain_to_signal`, `signal_to_plain`, `signal_to_709`
pub const HLSL: &str = include_str!("hdr.hlsl");

/// What the numbers in the back buffer mean
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Signal {
    /// Ordinary gamma-coded colours
    #[default]
    Sdr,
    /// PQ codes, Rec.2020
    Hdr10,
    /// Linear Rec.709, 1.0 = 80 nits
    ScRgb,
}

impl Signal {
    /// The `kind` argument of the HLSL helpers
    pub fn code(self) -> f32 {
        match self {
            Signal::Sdr => 0.0,
            Signal::Hdr10 => 1.0,
            Signal::ScRgb => 2.0,
        }
    }

    pub(crate) fn of(format: DXGI_FORMAT, hdr: bool) -> Self {
        match format {
            // Flip-model FP16 back buffers are linear unless told otherwise
            DXGI_FORMAT_R16G16B16A16_FLOAT => Signal::ScRgb,
            DXGI_FORMAT_R10G10B10A2_UNORM if hdr => Signal::Hdr10,
            _ => Signal::Sdr,
        }
    }
}

/// 0 = nobody has said yet, 1 = off, 2 = on; the last one to switch it wins
static SWITCH: AtomicU8 = AtomicU8::new(0);

/// Record that the display was switched into or out of HDR
pub fn set_hdr(on: bool) {
    SWITCH.store(1 + u8::from(on), Ordering::Relaxed);
}

/// The last switch seen, if any
pub fn hdr() -> Option<bool> {
    match SWITCH.load(Ordering::Relaxed) {
        0 => None,
        v => Some(v == 2),
    }
}

pub(crate) fn signal(format: DXGI_FORMAT) -> Signal {
    Signal::of(format, hdr() == Some(true))
}

const LAYER: &str = r#"
cbuffer Params:register(b0) {float layer_signal;};
Texture2D<float4> ui:register(t0);
Texture2D<float4> game:register(t1);
float4 vs_main(uint id:SV_VertexID):SV_Position {return float4(id==1?3.0:-1.0,id==2?-3.0:1.0,0.0,1.0);}
float4 ps_main(float4 pos:SV_Position):SV_Target {
    int3 at=int3(pos.xy,0);
    float4 u=ui.Load(at);
    if(u.a<=0.0) discard;
    // Blend in the UI's own colour space, so translucent colours come out as they do in SDR
    float3 back=signal_to_709(signal_in(game.Load(at).rgb,layer_signal),layer_signal);
    float3 mixed=saturate(u.rgb/u.a)*u.a+back*(1.0-u.a);
    return float4(signal_out(plain_to_signal(mixed,layer_signal),layer_signal),1.0);
}
"#;

const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;

/// The UI layer, a copy of the game's image, and the pass that joins them. Exists only while the signal is HDR.
pub(crate) struct Layer {
    pub(crate) size: (u64, u32),
    pub(crate) format: DXGI_FORMAT,
    /// imgui's own pipeline, for this layer's format and with alpha that adds up
    pub(crate) ui_signature: ID3D12RootSignature,
    pub(crate) ui_pipeline: ID3D12PipelineState,
    ui: ID3D12Resource,
    game: ID3D12Resource,
    signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    rtv: ID3D12DescriptorHeap,
    srv: ID3D12DescriptorHeap,
}

impl Layer {
    pub(crate) const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

    pub(crate) unsafe fn new(
        device: &ID3D12Device,
        size: (u64, u32),
        format: DXGI_FORMAT,
        node_mask: u32,
        (ui_signature, ui_pipeline): (ID3D12RootSignature, ID3D12PipelineState),
    ) -> Result<Self> {
        let texture = |format, target: bool| -> Result<ID3D12Resource> {
            let clear = D3D12_CLEAR_VALUE { Format: format, ..Default::default() };
            let mut out: Option<ID3D12Resource> = None;
            device.CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    CreationNodeMask: node_mask,
                    VisibleNodeMask: node_mask,
                    ..Default::default()
                },
                D3D12_HEAP_FLAG_NONE,
                &D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: size.0,
                    Height: size.1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: format,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Flags: if target {
                        D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET
                    } else {
                        D3D12_RESOURCE_FLAG_NONE
                    },
                    ..Default::default()
                },
                READ,
                target.then_some(&clear as *const _),
                &mut out,
            )?;
            out.ok_or_else(windows::core::Error::from_thread)
        };
        let ui = texture(Self::FORMAT, true)?;
        let game = texture(format, false)?;
        let heap = |kind, count, flags| -> Result<ID3D12DescriptorHeap> {
            device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: kind,
                NumDescriptors: count,
                Flags: flags,
                NodeMask: node_mask,
            })
        };
        let rtv = heap(D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 1, D3D12_DESCRIPTOR_HEAP_FLAG_NONE)?;
        device.CreateRenderTargetView(&ui, None, rtv.GetCPUDescriptorHandleForHeapStart());
        let srv = heap(
            D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            2,
            D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
        )?;
        let step =
            device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        for (i, texture) in [&ui, &game].into_iter().enumerate() {
            let ptr = srv.GetCPUDescriptorHandleForHeapStart().ptr + i * step;
            device.CreateShaderResourceView(texture, None, D3D12_CPU_DESCRIPTOR_HANDLE { ptr });
        }
        let source = format!("{HLSL}{LAYER}");
        let (signature, pipeline) = super::backend::dx12::full_screen_pass(
            device,
            node_mask,
            &source,
            format,
        )?;
        Ok(Self { size, format, ui_signature, ui_pipeline, ui, game, signature, pipeline, rtv, srv })
    }

    /// Clear the layer and make it the render target
    pub(crate) unsafe fn begin(&self, list: &ID3D12GraphicsCommandList) {
        change(list, &[(&self.ui, READ, D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        let view = self.rtv.GetCPUDescriptorHandleForHeapStart();
        list.ClearRenderTargetView(view, &[0.0; 4], None);
        list.OMSetRenderTargets(1, Some(&view), false, None);
    }

    /// Put the layer on `target`, which is in the RENDER_TARGET state before and after
    pub(crate) unsafe fn end(
        &self,
        list: &ID3D12GraphicsCommandList,
        target: &ID3D12Resource,
        view: D3D12_CPU_DESCRIPTOR_HANDLE,
        signal: Signal,
    ) {
        let (drawn, from, to) = (
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            D3D12_RESOURCE_STATE_COPY_SOURCE,
            D3D12_RESOURCE_STATE_COPY_DEST,
        );
        change(list, &[(&self.ui, drawn, READ), (target, drawn, from), (&self.game, READ, to)]);
        list.CopyResource(&self.game, target);
        change(list, &[(target, from, drawn), (&self.game, to, READ)]);
        let (w, h) = self.size;
        list.OMSetRenderTargets(1, Some(&view), false, None);
        list.RSSetViewports(&[D3D12_VIEWPORT {
            Width: w as f32,
            Height: h as f32,
            MaxDepth: 1.0,
            ..Default::default()
        }]);
        list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 }]);
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list.SetDescriptorHeaps(&[Some(self.srv.clone())]);
        list.SetGraphicsRootSignature(&self.signature);
        list.SetPipelineState(&self.pipeline);
        list.SetGraphicsRoot32BitConstants(0, 1, (&signal.code() as *const f32).cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, self.srv.GetGPUDescriptorHandleForHeapStart());
        list.DrawInstanced(3, 1, 0, 0);
    }
}

unsafe fn change(
    list: &ID3D12GraphicsCommandList,
    changes: &[(&ID3D12Resource, D3D12_RESOURCE_STATES, D3D12_RESOURCE_STATES)],
) {
    let barriers: Vec<_> =
        changes.iter().map(|(r, from, to)| crate::util::create_barrier(r, *from, *to)).collect();
    list.ResourceBarrier(&barriers);
    barriers.into_iter().for_each(crate::util::drop_barrier);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ten_bit_format_alone_does_not_mean_hdr() {
        assert_eq!(Signal::of(DXGI_FORMAT_R10G10B10A2_UNORM, false), Signal::Sdr);
        assert_eq!(Signal::of(DXGI_FORMAT_R10G10B10A2_UNORM, true), Signal::Hdr10);
        assert_eq!(Signal::of(DXGI_FORMAT_R8G8B8A8_UNORM, true), Signal::Sdr);
        assert_eq!(Signal::of(DXGI_FORMAT_R16G16B16A16_FLOAT, false), Signal::ScRgb);
    }
}
