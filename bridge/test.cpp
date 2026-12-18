// Load both actual binaries with the mod's existing per-process guard held.
// This test does not start the game, load its image, or install any hooks.
#include <vise.hpp>
#include <windows.h>
#include <string>
#include <iostream>
static vise_event_fn receive{};
static vise_tick_fn tick{};
static void* onTick{};
static bool pong{};
static std::string str(vise_str_view_t v){return {v.data,v.len};}
int wmain(int argc, wchar_t** argv){
    if(argc!=3)return 1;
    auto name=L"Local\\phonemod-"+std::to_wstring(GetCurrentProcessId());
    HANDLE guard=CreateMutexW(nullptr,FALSE,name.c_str());
    if(!guard || !LoadLibraryW(argv[1]))return 2;
    auto bridge=LoadLibraryW(argv[2]);
    if(!bridge)return 3;
    auto init=reinterpret_cast<vise_plugin_entry_fn>(GetProcAddress(bridge,"vise_plugin_init"));
    if(!init)return 4;
    vise_host_api_v1 host{};
    host.size=sizeof host;
    host.abi_major=VISE_ABI_MAJOR;
    host.abi_minor=VISE_ABI_MINOR;
    host.register_tick=[](void*,vise_tick_fn f,void* u,vise_handle_t* h){
        tick=f; onTick=u; h->id=1;return VISE_OK;
    };
    host.subscribe_event=[](void*,vise_str_view_t n,vise_event_fn f,void*,vise_handle_t* h){
        if(str(n)!="vice:request")return VISE_ERR_INVALID_ARG;
        receive=f; h->id=2;return VISE_OK;
    };
    host.emit_event=[](void*,vise_str_view_t n,vise_str_view_t msg,uint32_t flags){
        pong=str(n)=="vice:reply" && str(msg)=="\"pong\"" && flags==VISE_EVENT_EMIT_DEFERRED;
        return VISE_OK;
    };
    vise_plugin_info_v1 info{};
    info.size=sizeof info;
    if(init(&host,&info)!=VISE_OK||!tick||!receive)return 5;
    tick(onTick,0.016);
    receive(nullptr,vise::view("vice:request"),vise::view("\"ping\""));
    tick(onTick,0.016);
    if(!pong)return 6;
    std::cout<<"OK: VISE plugin -> Rust DLL -> deferred VISE reply\n";
    return 0;
}
