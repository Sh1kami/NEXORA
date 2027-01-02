// SOURCE CANDIDATE ONLY: temporary disposable GitHub-hosted synthetic QA.
// Do not compile/run on the owner's PC. No production process, endpoint or credentials.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <initguid.h>
#include <fwpmu.h>
#include <sddl.h>
#include <lm.h>
#include <rpc.h>
#include <array>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <cwchar>
#include <string>
#include "wfp_scope.h"
#pragma comment(lib,"Fwpuclnt.lib")
#pragma comment(lib,"Advapi32.lib")
#pragma comment(lib,"Netapi32.lib")
#pragma comment(lib,"Rpcrt4.lib")

namespace {
void diagnostic(const char* stage,DWORD code=0) {
    std::printf("WFP_DIAGNOSTIC stage=%s code=%lu\n",stage,static_cast<unsigned long>(code));
    std::fflush(stdout);
}
constexpr wchar_t label[] = L"NEXORA disposable synthetic isolation proof";
static_assert(FWP_ACTRL_MATCH_FILTER==1,"SDK MATCH_FILTER value must match the exact fixture SDDL");
bool env_is(const wchar_t* name,const wchar_t* value) {
    wchar_t b[128]{};
    DWORD n=GetEnvironmentVariableW(name,b,128);
    return n>0&&n<128&&wcscmp(b,value)==0;
}
bool hosted() {
    wchar_t approved[64]{};
    DWORD n=GetEnvironmentVariableW(L"APPROVED_CONTROLLER_SHA",approved,64);
    if(n!=40)return false;
    for(unsigned i=0;i<n;++i)if(!((approved[i]>=L'0'&&approved[i]<=L'9')||(approved[i]>=L'a'&&approved[i]<=L'f')))return false;
    return env_is(L"RUNNER_ENVIRONMENT",L"github-hosted")&&env_is(L"GITHUB_ACTIONS",L"true")
        &&env_is(L"RUNNER_OS",L"Windows")&&env_is(L"GITHUB_REPOSITORY",L"Sh1kami/NEXORA")
        &&env_is(L"GITHUB_REPOSITORY_ID",L"1493284579")&&env_is(L"GITHUB_REF",L"refs/heads/main")
        &&env_is(L"GITHUB_EVENT_NAME",L"workflow_dispatch")&&env_is(L"GITHUB_RUN_ATTEMPT",L"1")
        &&env_is(L"GITHUB_SHA",approved)&&env_is(L"GITHUB_WORKFLOW_SHA",approved);
}
bool fixture_name(const wchar_t* n) {
    if(wcslen(n)!=17||wcsncmp(n,L"NexQA",5)!=0)return false;
    for(unsigned i=5;i<17;++i)if(!((n[i]>=L'0'&&n[i]<=L'9')||(n[i]>=L'a'&&n[i]<=L'f')))return false;
    return true;
}
bool exact_local_user(const wchar_t* name,PSID sid) {
    if(!fixture_name(name)||!IsValidSid(sid)){diagnostic("account-shape");return false;}
    LPBYTE b=nullptr;
    NET_API_STATUS status=NetUserGetInfo(nullptr,name,23,&b);
    if(status!=NERR_Success||!b){if(b)NetApiBufferFree(b);diagnostic("account-lookup",status);return false;}
    auto info=reinterpret_cast<USER_INFO_23*>(b);
    const char* mismatch=nullptr;
    if(!info->usri23_name||wcscmp(info->usri23_name,name)!=0)mismatch="account-name";
    else if(!info->usri23_comment||wcscmp(info->usri23_comment,L"Disposable Nexora synthetic hosted preflight")!=0)mismatch="account-description";
    else if(!info->usri23_user_sid||!IsValidSid(info->usri23_user_sid)||!EqualSid(sid,info->usri23_user_sid))mismatch="account-sid";
    else if((info->usri23_flags&UF_ACCOUNTDISABLE)!=0||(info->usri23_flags&UF_NORMAL_ACCOUNT)==0)mismatch="account-flags";
    NetApiBufferFree(b);
    if(mismatch){diagnostic(mismatch);return false;}
    HANDLE token=nullptr;
    if(!OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&token)){diagnostic("controller-token-open",GetLastError());return false;}
    DWORD need=0;
    GetTokenInformation(token,TokenUser,nullptr,0,&need);
    alignas(TOKEN_USER) std::array<BYTE,1024> storage{};
    bool ok=need>0&&need<=storage.size();
    if(!ok)diagnostic("controller-token-size");
    else if(!GetTokenInformation(token,TokenUser,storage.data(),static_cast<DWORD>(storage.size()),&need)){diagnostic("controller-token-read",GetLastError());ok=false;}
    else if(EqualSid(sid,reinterpret_cast<TOKEN_USER*>(storage.data())->User.Sid)){diagnostic("controller-token-identity");ok=false;}
    TOKEN_ELEVATION elevation{};DWORD elevationBytes=0;
    if(ok&&!GetTokenInformation(token,TokenElevation,&elevation,sizeof(elevation),&elevationBytes)){diagnostic("controller-elevation-read",GetLastError());ok=false;}
    else if(ok&&(elevationBytes!=sizeof(elevation)||elevation.TokenIsElevated==0)){diagnostic("controller-elevation-value");ok=false;}
    CloseHandle(token);
    return ok;
}
bool exact_sd(PSECURITY_DESCRIPTOR sd,PSID sid,DWORD bytes) {
    if(!sd||!IsValidSecurityDescriptor(sd)){diagnostic("sd-invalid");return false;}
    if(GetSecurityDescriptorLength(sd)!=bytes){diagnostic("sd-length");return false;}
    SECURITY_DESCRIPTOR_CONTROL control{};DWORD revision=0;
    if(!GetSecurityDescriptorControl(sd,&control,&revision)){diagnostic("sd-control-read",GetLastError());return false;}
    if((control&SE_SELF_RELATIVE)==0||(control&SE_DACL_PROTECTED)==0){diagnostic("sd-control-flags");return false;}
    BOOL present=FALSE,defaulted=FALSE;PACL acl=nullptr;
    if(!GetSecurityDescriptorDacl(sd,&present,&acl,&defaulted)){diagnostic("sd-dacl-read",GetLastError());return false;}
    if(!present||!acl||acl->AceCount!=1){diagnostic("sd-dacl-shape");return false;}
    BOOL saclPresent=FALSE,saclDefaulted=FALSE;PACL sacl=nullptr;
    if(!GetSecurityDescriptorSacl(sd,&saclPresent,&sacl,&saclDefaulted)){diagnostic("sd-sacl-read",GetLastError());return false;}
    if(saclPresent){diagnostic("sd-sacl-present");return false;}
    void* raw=nullptr;if(!GetAce(acl,0,&raw)||!raw){diagnostic("sd-ace-read",GetLastError());return false;}
    auto ace=static_cast<ACCESS_ALLOWED_ACE*>(raw);
    if(ace->Header.AceType!=ACCESS_ALLOWED_ACE_TYPE||ace->Header.AceFlags!=0){diagnostic("sd-ace-type");return false;}
    if(ace->Header.AceSize!=FIELD_OFFSET(ACCESS_ALLOWED_ACE,SidStart)+GetLengthSid(sid)){diagnostic("sd-ace-size");return false;}
    if(ace->Mask!=FWP_ACTRL_MATCH_FILTER){diagnostic("sd-ace-mask");return false;}
    if(!IsValidSid(&ace->SidStart)||!EqualSid(sid,&ace->SidStart)){diagnostic("sd-ace-sid");return false;}
    return true;
}
bool guid_new(GUID& id){RPC_STATUS r=UuidCreate(&id);return r==RPC_S_OK||r==RPC_S_UUID_LOCAL_ONLY;}
struct FilterSpec{GUID layer;bool v4;};
const char* addStages[]={"add-connect-v4","add-connect-v6","add-recv-v4","add-recv-v6"};
const char* readStages[]={"read-connect-v4","read-connect-v6","read-recv-v4","read-recv-v6"};
const FilterSpec filters[]={
    {FWPM_LAYER_ALE_AUTH_CONNECT_V4,true},{FWPM_LAYER_ALE_AUTH_CONNECT_V6,false},
    {FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,true},{FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,false}
};
bool validate_filter(const FWPM_FILTER0& f,const FilterSpec& spec,const GUID& sublayer,PSID sid) {
    if(!IsEqualGUID(f.layerKey,spec.layer)||!IsEqualGUID(f.subLayerKey,sublayer)||
       f.action.type!=FWP_ACTION_BLOCK||f.numFilterConditions!=2||!f.filterCondition||
       (f.flags&(FWPM_FILTER_FLAG_PERSISTENT|FWPM_FILTER_FLAG_DISABLED|FWPM_FILTER_FLAG_BOOTTIME|FWPM_FILTER_FLAG_HAS_PROVIDER_CONTEXT|FWPM_FILTER_FLAG_PERMIT_IF_CALLOUT_UNREGISTERED))!=0)return false;
    unsigned seenUser=0,seenAddress=0;
    for(UINT32 i=0;i<f.numFilterConditions;++i){
        const auto& c=f.filterCondition[i];
        if(IsEqualGUID(c.fieldKey,FWPM_CONDITION_ALE_USER_ID)){
            if(c.matchType!=FWP_MATCH_EQUAL||c.conditionValue.type!=FWP_SECURITY_DESCRIPTOR_TYPE||
               !c.conditionValue.sd||!exact_sd(c.conditionValue.sd->data,sid,c.conditionValue.sd->size))return false;
            ++seenUser;
        }else if(IsEqualGUID(c.fieldKey,FWPM_CONDITION_IP_REMOTE_ADDRESS)){
            if(c.matchType!=FWP_MATCH_NOT_EQUAL)return false;
            if(spec.v4){
                if(c.conditionValue.type!=FWP_UINT32||c.conditionValue.uint32!=nexora_qa::exact_v4_loopback)return false;
            }else{
                if(c.conditionValue.type!=FWP_BYTE_ARRAY16_TYPE||!c.conditionValue.byteArray16||
                   std::memcmp(c.conditionValue.byteArray16->byteArray16,nexora_qa::exact_v6_loopback.data(),16)!=0)return false;
            }
            ++seenAddress;
        }else return false;
    }
    return seenUser==1&&seenAddress==1;
}
bool install(HANDLE engine,const GUID& sublayer,PSID sid,FWP_BYTE_BLOB& sd,std::array<UINT64,4>& ids) {
    const DWORD begin=FwpmTransactionBegin0(engine,0);if(begin!=ERROR_SUCCESS){diagnostic("transaction-begin",begin);return false;}
    FWPM_SUBLAYER0 sub{};sub.subLayerKey=sublayer;
    sub.displayData.name=const_cast<wchar_t*>(label);sub.weight=0x8000;
    const DWORD subadd=FwpmSubLayerAdd0(engine,&sub,nullptr);bool ok=subadd==ERROR_SUCCESS;if(!ok)diagnostic("sublayer-add",subadd);
    for(unsigned i=0;i<ids.size()&&ok;++i){
        const auto& spec=filters[i];
        FWP_BYTE_ARRAY16 v6{};
        std::memcpy(v6.byteArray16,nexora_qa::exact_v6_loopback.data(),16);
        FWPM_FILTER_CONDITION0 cond[2]{};
        cond[0].fieldKey=FWPM_CONDITION_ALE_USER_ID;cond[0].matchType=FWP_MATCH_EQUAL;
        cond[0].conditionValue.type=FWP_SECURITY_DESCRIPTOR_TYPE;cond[0].conditionValue.sd=&sd;
        cond[1].fieldKey=FWPM_CONDITION_IP_REMOTE_ADDRESS;cond[1].matchType=FWP_MATCH_NOT_EQUAL;
        if(spec.v4){cond[1].conditionValue.type=FWP_UINT32;cond[1].conditionValue.uint32=nexora_qa::exact_v4_loopback;}
        else{cond[1].conditionValue.type=FWP_BYTE_ARRAY16_TYPE;cond[1].conditionValue.byteArray16=&v6;}
        FWPM_FILTER0 f{};
        ok=guid_new(f.filterKey);
        f.displayData.name=const_cast<wchar_t*>(label);f.layerKey=spec.layer;f.subLayerKey=sublayer;
        f.action.type=FWP_ACTION_BLOCK;f.weight.type=FWP_EMPTY;f.numFilterConditions=2;f.filterCondition=cond;
        if(ok){const DWORD add=FwpmFilterAdd0(engine,&f,nullptr,&ids[i]);ok=add==ERROR_SUCCESS&&ids[i]!=0;if(!ok)diagnostic(addStages[i],add);}else diagnostic("filter-guid");
    }
    if(!ok){FwpmTransactionAbort0(engine);return false;}
    const DWORD commit=FwpmTransactionCommit0(engine);if(commit!=ERROR_SUCCESS){diagnostic("transaction-commit",commit);FwpmTransactionAbort0(engine);return false;}
    FWPM_SUBLAYER0* storedSub=nullptr;
    const DWORD getSub=FwpmSubLayerGetByKey0(engine,&sublayer,&storedSub);bool verifiedSub=getSub==ERROR_SUCCESS&&storedSub
        &&IsEqualGUID(storedSub->subLayerKey,sublayer)&&storedSub->flags==0&&storedSub->weight==0x8000;
    if(storedSub)FwpmFreeMemory0(reinterpret_cast<void**>(&storedSub));
    if(!verifiedSub){diagnostic("sublayer-readback",getSub);return false;}
    for(unsigned i=0;i<ids.size();++i){
        FWPM_FILTER0* f=nullptr;
        const DWORD getFilter=FwpmFilterGetById0(engine,ids[i],&f);bool verified=getFilter==ERROR_SUCCESS&&f&&validate_filter(*f,filters[i],sublayer,sid);
        if(f)FwpmFreeMemory0(reinterpret_cast<void**>(&f));
        if(!verified){diagnostic(readStages[i],getFilter);return false;}
    }
    return true;
}
bool wait_for_stop(){
    // Parent sends exactly one STOP line and closes its anonymous pipe. EOF without STOP is failure.
    HANDLE pipe=GetStdHandle(STD_INPUT_HANDLE);
    if(pipe==INVALID_HANDLE_VALUE||GetFileType(pipe)!=FILE_TYPE_PIPE)return false;
    const ULONGLONG limit=GetTickCount64()+150000;
    std::string command;command.reserve(8);
    while(GetTickCount64()<limit){
        DWORD available=0;
        if(!PeekNamedPipe(pipe,nullptr,0,nullptr,&available,nullptr)){
            DWORD error=GetLastError();
            return (error==ERROR_BROKEN_PIPE||error==ERROR_PIPE_NOT_CONNECTED)
                &&(command=="STOP\n"||command=="STOP\r\n");
        }
        if(!available){Sleep(25);continue;}
        char b[8];DWORD got=0;
        if(!ReadFile(pipe,b,available>sizeof(b)?static_cast<DWORD>(sizeof(b)):available,&got,nullptr)||!got)return false;
        command.append(b,got);
        if(command.size()>6||!(std::string("STOP\n").rfind(command,0)==0||std::string("STOP\r\n").rfind(command,0)==0))return false;
    }
    return false;
}
bool removed(const std::array<UINT64,4>& ids,const GUID& sublayer){
    HANDLE e=nullptr;
    if(FwpmEngineOpen0(nullptr,RPC_C_AUTHN_WINNT,nullptr,nullptr,&e)!=ERROR_SUCCESS)return false;
    bool ok=true;
    for(auto id:ids){
        if(!id)continue;
        FWPM_FILTER0* f=nullptr;
        DWORD result=FwpmFilterGetById0(e,id,&f);
        if(f)FwpmFreeMemory0(reinterpret_cast<void**>(&f));
        if(result!=static_cast<DWORD>(FWP_E_FILTER_NOT_FOUND))ok=false;
    }
    FWPM_SUBLAYER0* sub=nullptr;
    DWORD result=FwpmSubLayerGetByKey0(e,&sublayer,&sub);
    if(sub)FwpmFreeMemory0(reinterpret_cast<void**>(&sub));
    if(result!=static_cast<DWORD>(FWP_E_SUBLAYER_NOT_FOUND))ok=false;
    if(FwpmEngineClose0(e)!=ERROR_SUCCESS)ok=false;
    return ok;
}
}
int wmain(int argc,wchar_t** argv){
    if(argc!=3||!hosted()){diagnostic("hosted-guard");return 10;}
    HANDLE pipe=GetStdHandle(STD_INPUT_HANDLE);
    if(pipe==INVALID_HANDLE_VALUE||GetFileType(pipe)!=FILE_TYPE_PIPE){diagnostic("stdin-pipe");return 10;}
    PSID sid=nullptr;
    if(!ConvertStringSidToSidW(argv[2],&sid)||!exact_local_user(argv[1],sid)){if(sid)LocalFree(sid);diagnostic("exact-account");return 11;}
    std::wstring sddl=L"D:P(A;;0x00000001;;;"+std::wstring(argv[2])+L")";
    PSECURITY_DESCRIPTOR descriptor=nullptr;ULONG bytes=0;
    if(!ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.c_str(),SDDL_REVISION_1,&descriptor,&bytes)) {diagnostic("descriptor-convert",GetLastError());if(descriptor)LocalFree(descriptor);LocalFree(sid);return 12;}
    if(!exact_sd(descriptor,sid,bytes)){LocalFree(descriptor);LocalFree(sid);diagnostic("descriptor-exact");return 12;}
    FWP_BYTE_BLOB sd{bytes,reinterpret_cast<UINT8*>(descriptor)};
    FWPM_SESSION0 session{};session.flags=FWPM_SESSION_FLAG_DYNAMIC;session.txnWaitTimeoutInMSec=5000;
    session.displayData.name=const_cast<wchar_t*>(label);
    GUID sub{};
    HANDLE engine=nullptr;
    std::array<UINT64,4> ids{};
    bool ok=guid_new(sub);if(!ok)diagnostic("sublayer-guid");if(ok){const DWORD open=FwpmEngineOpen0(nullptr,RPC_C_AUTHN_WINNT,nullptr,&session,&engine);ok=open==ERROR_SUCCESS;if(!ok)diagnostic("engine-open",open);}
    if(ok)ok=install(engine,sub,sid,sd,ids);
    if(ok){std::puts("WFP_READY count=4");std::fflush(stdout);ok=wait_for_stop();}
    // Closing the dynamic session unconditionally removes its filters and sublayer.
    bool clean=true;
    if(engine){
        if(FwpmEngineClose0(engine)!=ERROR_SUCCESS)clean=false;
        if(!removed(ids,sub))clean=false;
    }
    if(!clean){std::puts("WFP_CLEANUP_FAILED");std::fflush(stdout);}
    else if(!ok){std::puts(engine?"WFP_CLEANUP_PROOF state=removed":"WFP_CLEANUP_PROOF state=no-engine");std::fflush(stdout);}
    ok=ok&&clean;
    LocalFree(descriptor);LocalFree(sid);
    if(ok){std::puts("WFP_CLEANED count=4");std::fflush(stdout);return 0;}
    return 13;
}
