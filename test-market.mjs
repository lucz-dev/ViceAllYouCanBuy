import fs from 'node:fs'
import {LuauState} from 'luau-web'
const read=p=>fs.readFileSync(new URL(p,import.meta.url),'utf8')
const lines=read('src/offers.txt').trim().split(/\r?\n/).map(x=>x.split('|'))
const catalog=(owned=[])=>'market|12|'+lines.map(([id,kind,name,price,rate,x,y,z])=>
 [id,kind,name,price,Number(owned.includes(id)),rate,owned.includes(id)?2*rate:0,x,y,z].join(',')).join('|')
const vm=await LuauState.createAsync()
const source=`
local tick,hud,receive,launch,token,key,command,gps,mission,displayed,delay
local phone={
 app_add=function(k,n,icon) assert(icon==k.."_icon") assert((k=="vice_wake" and n=="FLY & FLOAT") or (k=="vice_keys" and n=="PALMA REALTY")) return if n=="FLY & FLOAT" then 1 else 2 end,
 app_poll=function(id) if launch==id then launch=nil return id end return 0 end,
 screen_state=function() return {overlay_token=token,home_active=true} end,
 overlay_set=function(id,on) token=if on then id else 0 return true end,
}
local function require(k)
 if k=="phone_app" then return {screen_pixels=function() return {x=0,y=0,w=320,h=620,is_open=true} end} end
 if k=="ui_kit_input" then return {device=function() return "pad" end,combo=function(_,k) return k==key end,block_game=function() end} end
 if k=="ui_kit_game" then return {install=function() end,next_tick=function() end} end
 error(k)
end
local vise={on_tick=function(f) tick=f end,log=function()end,story={is_mission_active=function()return mission==true end},
 events={emit=function(k,v) assert(k=="vice:request") if v=="page|off" then displayed=nil elseif string.sub(v,1,5)=="page|" then assert(#v<=155) displayed=v if not delay then receive("screenReady|"..string.split(v,"|")[2]) end else command=v end end,on=function(k,f) assert(k=="vice:reply") receive=f end},
 gameui={phone=phone,picture_load=function(path,name) assert(path=="vice_market_assets/tile-"..string.match(name,"vice_(%a+)_icon")..".png") return name end},
 native={available=function() return true end,call=function(name,sig,x,y,z) assert(name=="HUD::_SET_NEW_WAYPOINT_AT_COORD") gps={x,y,z} end},
 ui={on_hud=function(cb)hud=cb end}}
${read('scripts/vice_market.luau')}
local function press(k) key=k tick(.04) key=nil tick(.04) end
local function start(id)
 launch=id tick(.1) assert(command=="list" and token==id)
 receive("${catalog()}") tick(.25)
end
local function render(name) assert(displayed and not hud and visible,"native screen only "..name) end
start(1)
assert(#rows==4)
press("S") render("wake")
press("RETURN") press("RETURN") assert(gps[1]==-1104.19 and view=="list")
press("RETURN") press("S") press("RETURN") assert(view=="confirm" and choice==1)
press("RETURN") assert(command=="list" and view=="detail")
press("S") press("RETURN") press("S") mission=true press("RETURN") assert(command=="list")
mission=false press("RETURN") assert(command=="buy|12|dinghy" and wait)
press("RETURN") assert(wait)
receive("result|Purchase complete") assert(command=="list")
receive("${catalog(['dinghy'])}") assert(rows[2].owned) tick(.25)
press("RETURN") press("S") press("RETURN") assert(command=="use|12|dinghy")
receive("result|Your vehicle is ready") receive("${catalog(['dinghy'])}")
tick(.25) press("E") assert(#rows==5 and not action(rows[1]))
render("planes")
receive("${catalog(['northern'])}") assert(action(rows[1])=="buy")
press("BACK") assert(token==0)
start(2) assert(#rows==5)
press("S") press("S") render("keys")
delay=true press("RETURN") assert(view=="detail" and not visible)
press("RETURN") assert(view=="detail","cannot confirm an unseen page")
delay=false press("RIGHT") assert(photoIndex==2 and visible and string.find(displayed,"|bayside|detail|1|2|",1,true))
press("LEFT") assert(photoIndex==1 and choice==1)
press("LEFT") assert(photoIndex==2 and choice==1)
press("S") press("RIGHT") assert(photoIndex==1 and choice==2 and command=="list")
press("RETURN") press("RIGHT") assert(view=="confirm" and choice==1 and command=="list")
press("BACK") press("W") press("RETURN") assert(photoIndex==1 and choice==1)
press("BACK")
press("E") assert(#rows==1 and rows[1].id=="northern")
press("E") assert(#rows==5 and rows[1].id=="coffee")
render("business")
press("RETURN") press("S") press("RETURN") render("confirm")
receive("${catalog().replace('market|12','market|13')}") assert(view=="list" and slot=="13")
receive("${catalog(['coffee'])}") press("RETURN") press("S") press("RETURN")
assert(command=="collect|12|coffee")
receive("result|Income collected") token=0 tick(.1) assert(not app)
return "Fly & Float and Palma Realty: native frame gate, gallery, navigation, GPS, confirmation, mission, ownership, collection, pickup, slot change and closure OK"
`
try{
 console.log(await vm.loadstring(source,'test-market',true)())
} catch(e){console.error(e.message,source.split("\n")[Number(e.message.match(/:(\d+):/)?.[1])-1]);process.exitCode=1}finally{vm.destroy()}
