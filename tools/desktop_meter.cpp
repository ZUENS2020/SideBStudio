// Optional Windows instrument for a Side B --view-test child only.
// Build from an x64 MSVC shell with
// cl /nologo /std:c++17 /O2 /EHsc /Fo:out\meter.obj /Fe:out\meter.exe tools\desktop_meter.cpp
// The only CPU-visible texture is 1x1, over the QA tile in our test window.
// No screenshots or unrelated pixels are saved. Log valid sequence IDs only.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <dxgi1_2.h>
#include <wrl/client.h>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <vector>
#pragma comment(lib,"dxgi.lib")
#pragma comment(lib,"d3d11.lib")
#pragma comment(lib,"user32.lib")
using Microsoft::WRL::ComPtr;
using namespace std::chrono_literals;

// The QA marker occupies the first texel of the 128x80 field, stretched
// to the client rectangle. With Mitchell filtering and clamped edges the
// weight of the adjacent texel is (2-d)^2 (8-7*d)/18 for 1 <= d <= 2.
// Its zero at d=8/7 is 5/14 of a texel in from the edge. Choose the
// nearest physical pixel center. A fixed (3,3) loses whole bands of
// marker IDs on a 1440p display even with perfect presentation.
constexpr LONG marker_pixel(LONG extent, LONG texels) {
    return (5 * extent) / (14 * texels);
}
static_assert(marker_pixel(1180,128)==3 && marker_pixel(758,80)==3);
static_assert(marker_pixel(2560,128)==7 && marker_pixel(1440,80)==6);

struct Target {
    DWORD pid;
    HWND win{};
    bool owns(HWND h) const {
        DWORD actual=0;
        if(h) GetWindowThreadProcessId(h,&actual);
        return actual==pid;
    }
    static BOOL CALLBACK find(HWND h,LPARAM ctx) {
        auto &t=*(Target*)ctx;
        RECT rc{};
        if(!t.owns(h) || !IsWindowVisible(h) || !GetClientRect(h,&rc) || rc.right < 700) return TRUE;
        t.win=h;
        return FALSE;
    }
};
struct Sample { double time; int id; UINT accumulated; };
#define CHECK(call) do { HRESULT result=(call); if(FAILED(result)){fprintf(stderr,"Desktop meter line %d HRESULT 0x%08lx\n",__LINE__,result);return 3;} }while(0)

int main(int argc, char**argv){
    if(argc!=2) return 1;
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    Target target{static_cast<DWORD>(strtoul(argv[1],nullptr,10))};
    if(!target.pid) return 1;
    const auto start=std::chrono::steady_clock::now();
    while(!target.win && std::chrono::steady_clock::now()-start<4s){
        EnumWindows(Target::find,(LPARAM)&target);
        Sleep(20);
    }
    if(!target.win) return 2;
    HMONITOR screen=MonitorFromWindow(target.win,MONITOR_DEFAULTTONEAREST);
    ComPtr<IDXGIFactory1> factory;
    CHECK(CreateDXGIFactory1(IID_PPV_ARGS(&factory)));
    ComPtr<IDXGIAdapter1> gpu;
    ComPtr<IDXGIOutput1> output;
    DXGI_OUTPUT_DESC display{};
    for(UINT i=0; !output && factory->EnumAdapters1(i,&gpu)==S_OK; ++i){
        ComPtr<IDXGIOutput> monitor;
        for(UINT j=0;gpu->EnumOutputs(j,&monitor)==S_OK;++j){
            if(SUCCEEDED(monitor->GetDesc(&display)) && display.Monitor==screen){
                CHECK(monitor.As(&output));
                break;
            }
        }
    }
    if(!output || display.Rotation!=DXGI_MODE_ROTATION_IDENTITY) return 4;
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> ctx;
    CHECK(D3D11CreateDevice(gpu.Get(),D3D_DRIVER_TYPE_UNKNOWN,nullptr,0,nullptr,0,D3D11_SDK_VERSION,&device,nullptr,&ctx));
    ComPtr<IDXGIOutputDuplication> bridge;
    CHECK(output->DuplicateOutput(device.Get(),&bridge));
    D3D11_TEXTURE2D_DESC td{};
    td.Width=td.Height=td.ArraySize=td.MipLevels=td.SampleDesc.Count=1;
    td.Format=DXGI_FORMAT_B8G8R8A8_UNORM;
    td.Usage=D3D11_USAGE_STAGING;
    td.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
    // Pipeline the one-pixel readback. Waiting on the last GPU command
    // before releasing every frame would make the meter itself lose frames.
    struct Pending { ComPtr<ID3D11Texture2D> pixel; double time; UINT count; };
    constexpr unsigned depth=12;
    Pending pending[depth];
    for(auto &p:pending) CHECK(device->CreateTexture2D(&td,nullptr,&p.pixel));
    unsigned issued=0,read=0;
    LARGE_INTEGER fq{};
    QueryPerformanceFrequency(&fq);
    std::vector<Sample> records;
    int last=-1;
    unsigned frames=0,owned=0;
    auto drain=[&]()->HRESULT {
        auto &item=pending[read++%depth];
        D3D11_MAPPED_SUBRESOURCE map{};
        HRESULT status=ctx->Map(item.pixel.Get(),0,D3D11_MAP_READ,0,&map);
        if(FAILED(status)) return status;
        auto b=static_cast<const unsigned char*>(map.pData);
        int code=0;
        for(int k=0;k<3;k++){
            int level=int(b[k])-64;
            int q=(level+4)/8;
            if(q<0 || q>15 || abs(level-8*q)>2){code=-1;break;}
            code=(code<<4)|q;
        }
        ctx->Unmap(item.pixel.Get(),0);
        if(code>=0 && code!=last) {
            last=code;
            records.push_back({item.time,code,item.count});
        }
        return S_OK;
    };
    while(target.owns(target.win) && std::chrono::steady_clock::now()-start<18s){
        DXGI_OUTDUPL_FRAME_INFO info{};
        ComPtr<IDXGIResource> frame;
        HRESULT hr=bridge->AcquireNextFrame(90,&info,&frame);
        if(hr==DXGI_ERROR_WAIT_TIMEOUT) continue;
        if(hr==DXGI_ERROR_ACCESS_LOST) break;
        CHECK(hr);
        if(info.LastPresentTime.QuadPart!=0 && !IsIconic(target.win)){
            ++frames;
            RECT client{};
            const BOOL valid=GetClientRect(target.win,&client);
            POINT point={marker_pixel(client.right,128),marker_pixel(client.bottom,80)};
            if(valid && ClientToScreen(target.win,&point) && PtInRect(&display.DesktopCoordinates,point)
               && target.owns(WindowFromPoint(point))){
                ++owned;
                UINT x=point.x-display.DesktopCoordinates.left, y=point.y-display.DesktopCoordinates.top;
                D3D11_BOX region{x,y,0,x+1,y+1,1};
                ComPtr<ID3D11Texture2D> tex;
                CHECK(frame.As(&tex));
                auto &item=pending[issued++%depth];
                item.time=double(info.LastPresentTime.QuadPart)/fq.QuadPart;
                item.count=info.AccumulatedFrames;
                ctx->CopySubresourceRegion(item.pixel.Get(),0,0,0,0,tex.Get(),0,&region);
                ctx->Flush();
                if(issued-read==depth) CHECK(drain());
            }
        }
        CHECK(bridge->ReleaseFrame());
    }
    while(issued>read) CHECK(drain());
    for(const auto &s:records) printf("%.8f,%d,%u\n",s.time,s.id,s.accumulated);
    if(records.size()<30) fprintf(stderr,"Meter: %u images, %u with this test tile unoccluded, %zu matching IDs\n",frames,owned,records.size());
    return records.empty()?5:0;
}
