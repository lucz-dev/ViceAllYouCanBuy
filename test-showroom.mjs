import {LuauState} from 'luau-web'
import fs from 'node:fs'
const vm=await LuauState.createAsync()
const read=p=>fs.readFileSync(p,'utf8')
import {fileURLToPath} from 'node:url'
const active = process.env.VISE_SCRIPTS ? process.env.VISE_SCRIPTS+'/' : fileURLToPath(new URL('../VODKA/scripts/',import.meta.url))
const demo=read(process.argv[2] ?? new URL('scripts/vice_all_you_can_buy.luau',import.meta.url))
const source=file=>read(new URL('src/'+file,import.meta.url))
const groups=[...demo.matchAll(/stock=\{([\s\S]*?)\}\},/g)].map(m=>[...m[1].matchAll(/\{"(\w+)", "([^"]+)", (\d+), "([A-Za-z ]+)"\}/g)])
const checks=read(new URL('vehicle-checks.csv',import.meta.url)).trim().split(/\r?\n/).slice(1).map(l=>l.split(','))
// These identifiers must exist in the installed game UI tables.
for(const [file,token] of [['game_ui_icons','0x682549AA'],['game_ui_styles','0xE87FC040']]){
 if(!read(active+'lib/'+file+'.luau').includes(token))throw Error('Missing native map identifier '+token)
}
const trims=source("shopstock.rs")
const specs=new Map(source('vehicles.tsv').trim().split(/\r?\n/).map(x=>x.split('\t').reverse()))
const bikesByDealer=[["carbonrs","double","fcr","esskey"],["sanchez","manchez","cliffhanger","esskey","double"],["avarus","zombieb","cliffhanger","fcr"],["fcr"]]
const listed=new Map()
if(groups.length!==4||checks.length!==76)throw Error('Incorrect catalogue size')
for(const [i,group] of groups.entries()){
 if(group.length!==[21,22,21,4][i]+bikesByDealer[i].length)throw Error('Incomplete inventory at '+i)
 const bikes=group.filter(row=>row[4]==='Motorcycles').map(row=>row[1])
 if(JSON.stringify(bikes)!==JSON.stringify(bikesByDealer[i])||new Set(group.map(row=>row[1])).size!==group.length)throw Error('Incorrect motorcycle selection at '+i)
 for(const [j,[,model,name,price,category]] of group.entries()){
    const offer=JSON.stringify([name,price,category])
    if(listed.has(model)&&((category!=='Motorcycles'&&model!=='cypher')||listed.get(model)!==offer))throw Error('Invalid shared offer '+model)
    if(Number(price)<=0)throw Error('Inventory mismatch '+model)
    const row=checks.find(c=>c[0]===model)
    if(!row||row[7]!=='0'||row[1]!==specs.get(model)||!trims.includes('('+row[1]+', '+row[2]+', '+row[6]+')'))throw Error('Trim mismatch '+model)
    listed.set(model,offer)
 }
}
if(listed.size!==76)throw Error('Incorrect model count')
const supers=groups[2].filter(r=>r[4]==='Supercars').map(r=>r[1])
if(supers.join(',')!=='infernus2,furia,zorrusso,thrax')throw Error('Missing Sunrise supercars')
vm.loadstring(demo,'vice_all_you_can_buy',true)
const src=`
local key, pad, pressed, shown, note, tick, fail = "", "", false, false, "", nil, false
local hashes, count = {}, 0
local function hash(s)
 if not hashes[s] then count+=1 hashes[s]=count end
 return hashes[s]
end
local x,y,z,mission,car,order,writes,gps=1,2,3,false,false,nil,0,nil
local npc,room,otherRoom,speed,exists,facing=nil,42,42,0,true,1
local area,role,offset=0,3680381504,0
local forward=1.6
local protected=false
local customer=string.rep("c",16)
local target,label,labelId=nil,"STAFF MEMBER",-2
local function person(a) return a==npc or a==customer end
local rx,ry,unload,gameplay=0,0,nil,false
local lt,rt=0,0
local version,adds,pins,labels,firstFailure,lastLog=1,0,{},{},true,""
local cleanups={}
unload=function(reason) for _,fn in cleanups do fn(reason) end end
local eventReply
local vise={events={on=function(k,f) assert(k=="vice:reply") eventReply=f end,emit=function(k,v) assert(k=="vice:request") if v=="ping" then eventReply("pong") else assert(string.sub(v,1,3)=="v3|") order=v end end},on_unload=function(cb) table.insert(cleanups,cb) end,storage={get=function(k) if k=="order" then return order end end,set=function(k,v) assert(k=="order" and not string.find(v,"|o|",1,true),"no disk writes while browsing") if string.sub(v,1,3)=="v1|" then writes+=1 end order=v return true end},story={is_mission_active=function() return mission end},joaat=hash, log=function(s) lastLog=s end, on_tick=function(f) tick=f end, input={is_down=function(k) return key==k end,
pad_is_down=function(b) return (b=="A" and pad=="ACCEPT") or (b=="B" and pad=="CANCEL") or b==pad end,
pad_axis=function(k) return ({RX=rx,RY=ry,LT=lt,RT=rt})[k] or 0 end,just_pressed=function(k) return key==k end},
gameui={available=function() return true end,notice=function(_,_,msg) note=msg return 1 end},native={
available=function() return true end,
call=function(n,_,a,b,c,d,e,f,g)
 if n=="MAP::BLIP_ADD_FOR_COORDS" then
    if firstFailure and b==-1646.2 then firstFailure=false return 0 end
    adds+=1
    pins[adds]={style=a,x=b,y=c,z=d}
    return adds
 elseif n=="MAP::SET_BLIP_SPRITE" then pins[a].sprite=b
 elseif n=="MAP::BLIP_ADD_MODIFIER" then
    assert(pins[a] and b==0xB170E8AF)
    pins[a].pause=true
    return true
 elseif n=="MAP::_BLIP_SET_TEXT_BY_HASH" then pins[a].name=labels[b]
 elseif n=="MAP::GET_BLIP_COORDS" then
    local pin=pins[a]
    if pin then return pin.x,pin.y,pin.z end
    return 0,0,0
 elseif n=="MAP::DOES_BLIP_EXIST" then return pins[a]~=nil
 elseif n=="MAP::REMOVE_BLIP" then
    pins[buffer.readi32(a,0)]=nil
    buffer.writei32(a,0,0)
 end
 if n=="0x6A8DA5B50C5DE432" then n="PAD::IS_CONTROL_PRESSED" end
 if n=="CAMERA::IS_GAMEPLAY_CAM_RENDERING" then return gameplay
 elseif n=="ENTITY::GET_ENTITY_COORDS" then
    if person(a) then return x+offset,y+forward,z end
    return x,y,z
 elseif n=="PLAYER::GET_PLAYER_INTERACTION_TARGET_ENTITY" then
    assert(a==0 and c==false and d==true)
    if not target then return false end
    buffer.writestring(b,0,target)
    return true
 elseif n=="ENTITY::IS_ENTITY_A_PED" then return person(a)
 elseif n=="ENTITY::_GET_ENTITY_LABEL_HASH" then
    if a==customer then return 42 end
    return labelId
 elseif n=="VISE::_GET_TEXT_LABEL" then
    if label=="error" then error("label unavailable") end
    if not label then return 0 end
    assert(a==4294967294 or a==42,"unsigned label")
    local s=if a==42 then "Customer" else label
    buffer.writestring(b,0,s)
    return #s
 elseif n=="PED::_GET_PED_INTERACTION_PERSONALITY" then return -1105017035
 elseif n=="PED::_GET_PED_ROLE" then return role
 elseif n=="PED::_GET_ROLE_AREA_AMBIENT_TYPE_OF_PED" then return area
 elseif n=="PED::GET_CLOSEST_PED" then
    if not npc then return false end
    buffer.writestring(g,0,npc)
    return true
 elseif n=="ENTITY::DOES_ENTITY_EXIST" then return exists
 elseif n=="PED::IS_PED_A_PLAYER" or n=="ENTITY::IS_ENTITY_DEAD" then return false
 elseif n=="ENTITY::IS_ENTITY_A_MISSION_ENTITY" then return protected
 elseif n=="PED::IS_PED_HUMAN" then return true
 elseif n=="ENTITY::GET_ENTITY_SPEED" then return speed
 elseif n=="ENTITY::GET_ENTITY_FORWARD_VECTOR" then return 0,facing,0
 elseif n=="INTERIOR::GET_INTERIOR_FROM_ENTITY" then return if person(a) then otherRoom else room
 elseif n=="PED::IS_PED_IN_ANY_VEHICLE" then return car
 elseif n=="HUD::_SET_NEW_WAYPOINT_AT_COORD" then gps=a
 elseif n=="PLAYER::PLAYER_PED_ID" then return string.rep("a",16)
 elseif n=="ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS" then return 1,2,3
 elseif n=="PAD::IS_CONTROL_PRESSED" and b==0xD596CFB0 then return pressed
 elseif n=="PAD::IS_CONTROL_PRESSED" then return b==hash("INPUT_GAME_MENU_"..pad) or (pad=="PS_RIGHT" and b==0x110AD1D2) or (pad=="PS_UP" and b==0x911CB09E) or (pad=="PS_LEFT" and b==0xAD7FCC5B)
 elseif n=="VISE::_SET_TEXT_LABEL" then return true
 elseif n=="HUD::_CREATE_LOCALIZED_TEXT" then return "0x0000000000000001"
 elseif n=="HUD::_OPEN_LIST_MENU_AT_COORDS" then if fail then error("unavailable") end shown=true
 elseif n=="HUD::_CLOSE_LIST_MENU" then shown=false end
end}}
-- Native VISE bridge surface, exercised via the installed game_ui wrappers.
local function stub() return true end
local function surface(names)
 local t={}
 for k in string.gmatch(names,"%S+") do t[k]=stub end
 return t
end
local g=vise.gameui
for k,f in surface("cancel hud group group_poll group_close page page_poll page_close") do g[k]=f end
g.phone=surface("app_add app_remove reminder_add message_send feed_post wallpaper_set picture_set")
g.pause=surface("row_add row_remove")
g.settings=surface("section_add section_remove row_add row_remove")
g.radio=surface("station_add station_remove tile_set")
g.generation=function() return version end
g.status=function() return "map=ready text=ready map_sprites=ready" end
g.text_key=function(text) local id=hash(text) labels[id]=text return id end
g.text_key_release=function(id) labels[id]=nil return true end
local modules={}
local function require(k) return modules[k] end
` + ['ui_kit_font','ui_kit_draw','ui_kit_input','ui_kit_game','list_menu_helpers','prompt_helpers','game_ui_native','game_ui'].map(m=>'modules.'+m+'=(function()\n'+read(active+'lib/'+m+'.luau')+'\nend)()\n').join('') + `
`+demo+`
local runTick=tick
local ack=true
tick=function(dt)
 if ack and visit and visit.physical and not gameplay and dt>=.35 then eventReply("ready|"..visit.id.."|"..visit.model) end
 runTick(dt)
end
local function step(k,p,y)
 key=k or "" pad=p or "" pressed=y or false tick(0.016)
end
local function press(p) step("",p) step() end
local function checkMap(expected)
 local count=0
 local names={}
 for id,p in pins do
    count+=1
    assert(not names[p.name] and p.sprite==0x682549AA and p.pause,"unique dealership car pin")
    assert(p.style==0xE87FC040,"original dealership marker style")
    names[p.name]=p
 end
 assert(count==expected,"wrong number of map markers "..count.." "..lastLog)
 if expected==4 then
    for _,d in sites do
      local p=names[d.name]
      assert(p and p.x==d.x and p.y==d.y and p.z==d.z,"map/waypoint mismatch "..d.name)
    end
 end
end
tick(2)
checkMap(3)
tick(3.2)
checkMap(4)
for i=1,100 do step() end
assert(adds==4 and not gps and writes==0 and order==nil,"map must keep GPS and order state untouched")
pins[1]=nil
for i=1,33 do step() end
assert(adds==4,"wait for a second missing read before replacing")
for i=1,33 do step() end
checkMap(4)
assert(adds==5,"repair one vanished marker")
-- Renew all four pins when the UI bridge is reloaded.
version+=1
labels={}
step() tick(2)
checkMap(4)
local function noShortcut()
 step("NUMPAD7") assert(not shown,"numpad shortcut")
 step(55) assert(not shown,"keyboard shortcut")
end
local function startOrder(selection)
 noShortcut()
 step("NUMPAD6") assert(page=="staff" and shown,"dialogue first")
 press("ACCEPT") assert(page=="display","direct browser")
 for i=2,selection do press("RB") end
 tick(0.5)
 press("ACCEPT") assert(page=="order","confirm")
 press("DOWN")
end
step() noShortcut() step("NUMPAD6") assert(not seller and not shown,"no seller outside")
step("NUMPAD8") press("DOWN") press("ACCEPT") assert(gps==-1646.2,"gps")
step("NUMPAD8") press("DOWN") press("DOWN") press("DOWN") press("ACCEPT") assert(gps==-1625.10,"Ubermacht GPS")
x,y,z=-1646.2,-1745.4,5.5
tick(3) noShortcut() step("NUMPAD6") assert(not shown and not seller,"no fixed access")
npc=string.rep("b",16)
for _,bad in {"Customer","Not Staff Member","Staff Member Guest","",false,"error"} do
 label=bad
 step() tick(3) tick(1) step(54) step("NUMPAD6")
 assert(not seller and not shown and writes==0,"must reject "..tostring(bad))
end
label="STAFF MEMBER"
labelId=0 step("NUMPAD6") assert(not shown,"absent label hash")
-- Replay the Marlin session. Both people returned 0 for their label and the same role.
target=npc room=317185 otherRoom=317185
x,y,z=-1651.76,-1730.69,4.86
step() tick(1) step(54) assert(not shown and not seller,"civilian at observed position")
x,y,z=-1648.77,-1728.66,5.31
step() tick(1) step(54) assert(not shown and not seller,"civilian at desk")
area=-1677000817
x=-1651.76 step() tick(1) assert(seller==npc,"staff area away from first counter")
forward=6.1 step() tick(1) assert(not seller,"outside staff reach")
forward=5.9 step() tick(1) assert(seller==npc,"staff reachable from 5.9 m")
forward=1.6 x=-1648.77 step() tick(1) assert(seller==npc and Draw.count()>0,"Marlin L2 row")
target=nil step() assert(not seller and not shown,"release L2 clears row")
target=npc step("","",true) tick(1) assert(not shown,"no held Y")
step() step("","",true) assert(shown and page=="staff" and not seller,"Marlin L2 + Y")
press("ACCEPT") assert(page=="display" and not shown and visit.model=="primo","staff goes straight to Primo")
local icons={}
local oldIcon=Draw.icon
Draw.icon=function(name,...) icons[name]=true return oldIcon(name,...) end
gameplay=true press("ACCEPT") assert(not shown and not visit.ready and not icons.btn_a,"no purchase loading")
gameplay=false ack=false eventReply("spawned|"..visit.id.."|"..visit.model) assert(string.find(lastLog,"selection-to-spawn-ack",1,true)) eventReply("ready|"..(visit.id+1).."|"..visit.model) eventReply("ready|"..visit.id.."|other") tick(.6) assert(not visit.ready,"stale reply ignored") ack=true tick(0.6)
assert(icons.btn_dpad_left and icons.btn_dpad_right and icons.btn_dpad_up and icons.btn_dpad_down and icons.btn_rs and icons.btn_a and icons.btn_b and not icons.btn_y,"native control icons")
assert(Draw.count()<360,"UI budget")
local firstId=visit.id
step("","DPAD_DOWN") step("","DPAD_DOWN")
assert(browser.group==2 and visit.model=="primo" and visit.id==firstId and visit.ready,"held down, reuse same physical car")
step() press("DPAD_RIGHT") assert(choice==4 and visit.model=="asterope2","second sedan")
press("PS_LEFT") assert(choice==1,"native game left")
press("DPAD_LEFT") assert(choice==15 and visit.model=="intruder","wrap left in category")
press("DPAD_DOWN") assert(browser.group==3 and visit.model=="futo","sports")
press("PS_UP") assert(browser.group==2 and choice==15,"previous category remembers selected car")
step("W") step() assert(browser.group==1 and choice==1,"all vehicles")
step("W") step() assert(browser.group==6 and choice==23 and visit.model=="sanchez","wrap to motorcycles")
press("DPAD_LEFT") tick(0.5) assert(choice==27 and visit.model=="double" and visit.ready,"wrap left to Double-T")
press("DPAD_RIGHT") tick(0.5) assert(choice==23 and visit.model=="sanchez" and visit.ready,"wrap right to Sanchez")
step("S") step() tick(0.5) assert(browser.group==1 and choice==1 and visit.ready,"category forward wrap")
assert(serial("v2|123|456|")==123 and serial("v3|123|456|")==123)
rx,ry=0.02,-0.02 tick(0.1) assert(string.find(order,"|o|0|0|0|",1,true),order)
rx,ry=0.5,-0.5 tick(0.1) assert(string.find(order,"|o|32|-32|0|",1,true),order)
rx,ry=1,1 tick(0.1) assert(string.find(order,"|o|100|100|0|",1,true),order)
rx,ry=0,0 step("","",true) assert(string.find(order,"|o|0|0|0|",1,true),"neutral on release")
assert(not icons.btn_lt and not icons.btn_rt,"no zoom controls") lt=1 tick(.1) assert(string.find(order,"|o|0|0|0|",1,true),"held L2")
lt=0 tick(.1)
rt=1 tick(.1) assert(string.find(order,"|o|0|0|0|",1,true),order)
lt,rt=0.5,0 tick(.1) assert(string.find(order,"|o|0|0|0|",1,true),order)
lt=0 tick(.1)
step("PAGEUP") assert(string.find(order,"|o|0|0|0|",1,true),order)
step() step("UP") assert(string.find(order,"|o|0|72|0|",1,true),order)
step()
step(86) assert(visit.model=="primo" and visit.ready and not string.find(order,"|w|"),"no walk toggle")
step("","RB") step("","RB") assert(visit.model=="futo" and not visit.ready,"held RB")
step() press("PS_RIGHT") assert(visit.model=="sultan","game menu action")
for j=4,#sites[2].stock do
 press("RB") tick(0.5)
 assert(visit.model==sites[2].stock[j][1] and visit.ready and string.find(order,"|"..visit.model.."|o|",1,true),"physical model "..j)
 assert(Draw.count()<360,"UI budget "..visit.model)
end
press("RB") assert(visit.model=="primo","wrap forward")
press("LB") assert(visit.model=="double","wrap backward")
for j=#sites[2].stock-1,3,-1 do press("LB") assert(visit.model==sites[2].stock[j][1]) end
step("Q") step() assert(visit.model=="futo","keyboard back")
step("E") step() tick(0.5) assert(visit.model=="sultan" and visit.ready,"keyboard next")
press("ACCEPT") assert(page=="order" and shown and not visit and writes==0 and string.find(order,"|x|"),"separate confirmation")
press("CANCEL") assert(page=="display" and choice==3 and writes==0,"cancel back to current car")
press("CANCEL") assert(page=="staff" and not visit,"back to staff")
area=0 tick(1) assert(not shown and writes==0,"staff status lost")
for _,i in {1,3} do
 local branch=sites[i]
 x,y,z=branch.x,branch.y,branch.z
 if i==3 then
    x,y,z=-1627.09,-1796.64,5.33
    room,otherRoom=635393,635393
    area=MARLIN_AREA
    step() tick(2) step(54) assert(not shown and not seller,"Sunrise rejects Marlin area")
    area=1355606292
    x+=1.6
    step() tick(1) assert(seller==npc,"Sunrise staff away from desk")
    x-=1.6
    target=customer
    step(54) assert(not shown,"Sunrise customer at desk")
    target=npc
    area=0
 else
    room,otherRoom=389633,389633
    area=0
    x,y,z=-588.12,1474.94,3.08
    target=customer step() tick(1) step(54)
    assert(not seller and not shown,"Status explicit customer at counter")
    target=npc
    x,y,z=-587.84,1476.14,3.05
    step() tick(1) assert(seller==npc,"Status second observed position, beyond street radius")
    -- Real Status L2 targets. The label lookup returns zero for all three.
    area=1086875413
    x,y,z=-573.50,1483.03,3.02
    step() tick(1) assert(seller==npc,"Status Staff by the second station")
    x,y,z=-572.98,1481.99,2.99
    step() tick(1) assert(seller==npc,"Status Staff at first station")
    target=customer step() tick(1) assert(not seller,"customer label vetoes staff area")
    target=npc area=0 x,y,z=-570.29,1469.31,3.06
    step() tick(1) assert(not seller,"unconfirmed third NPC outside the staff area")
    x,y,z=-581,1460,3.07
    labelId=-2 label="Staff"
    step() tick(1) assert(seller==npc,"Status named staff away from desk")
    labelId=0
 end
 step() tick(2) step(54)
 assert(not seller and not shown,"no civilian "..branch.name)
 if i==3 then area=1355606292 else area=1086875413 x,y,z=-573.50,1483.03,3.02 end
 step() tick(1) assert(seller==npc,"staff area "..branch.name)
 step("","",true) assert(page=="staff" and shown,"open via Y at "..branch.name)
 press("ACCEPT")
 local suffix=if i==3 then "sunrise" else "status"
 for j,carInfo in branch.stock do
   if j>1 then press("RB") end
   assert(visit.model==carInfo[1])
   assert(visit.physical and visit.room==room and visit.id and not visit.ready)
   assert(string.find(order,"|"..carInfo[1].."|o|",1,true) and string.match(order,"|"..suffix.."$"))
   gameplay=true press("ACCEPT") assert(not visit.ready and page=="display" and writes==0)
   gameplay=false tick(.5) assert(visit.ready,branch.name.." camera")
   press("ACCEPT") press("ACCEPT") assert(page=="display" and visit and choice==j,"regular branch")
 end
 press("CANCEL") press("CANCEL") assert(not shown and writes==0,"browse only")
 assert(string.match(order,"|x|0|0|0|%d+|"..suffix.."$"),"display released "..suffix)
 area=0
end
room,otherRoom=317185,317185
x,y,z=-1648.77,-1728.66,5.31
assert(cash(165000)=="$165,000" and cash(1800)=="$1,800","English price format")
area=-1677000817 step(54) assert(page=="staff","Marlin 6")
labelId=42 label="Customer" tick(1) assert(not shown,"explicit nonstaff overrides desk")
area=0 target=nil x,y,z=-1646.2,-1745.4,5.5 room=317185 otherRoom=317185 label="STAFF MEMBER"
labelId=-2
target=customer step() tick(3) tick(1) step("NUMPAD6")
assert(not seller and not shown,"customer focused next to staff")
target=string.rep("d",16) step("NUMPAD6") assert(not shown,"non-ped target")
target=npc step() tick(3) tick(1) assert(seller==npc,"targeted staff")
target=customer step("","",true) assert(not shown and not seller,"changed target while pressing")
target=nil
for _,good in {"STAFF"," Staff   Member ", "Commesso", "COMMESSA", "Membro del personale"} do
 label=good step("NUMPAD6") assert(page=="staff" and shown,"valid label "..good)
 label="Customer" step() tick(1) assert(not shown,"close on lost staff status")
end
x,y,z=-1648.77,-1728.66,5.31 label="Staff Member" startOrder(1) label="Customer" press("ACCEPT")
assert(not shown and writes==0,"recheck staff before order")
label="STAFF MEMBER"
fail=true step("NUMPAD6") assert(not seller and not shown and note=="Menu unavailable.")
fail=false
step("NUMPAD6") press("ACCEPT")
step("","ACCEPT") step("","ACCEPT") step("","ACCEPT") assert(page=="display" and writes==0,"held accept")
step() press("CANCEL") assert(page=="staff" and writes==0,"back to staff")
step("NUMPAD9") assert(not shown and not seller,"dismiss")
startOrder(1) mission=true press("ACCEPT") assert(writes==0 and not shown,"mission")
mission=false startOrder(1) x=0 press("ACCEPT") assert(writes==0 and not shown,"left")
x=-1648.77 startOrder(1) press("ACCEPT") assert(order=="v1|1|2|primo|1800",tostring(order))
startOrder(1) press("ACCEPT") assert(writes==1,"replay")
tick(20) room,otherRoom=389633,389633 x,y,z=-587.60,1457,5
startOrder(2) press("ACCEPT") assert(order=="v1|2|1|growler|115000",order)
tick(20) x,y,z=-1638.5,-1787.70,5.6
step(54) press("ACCEPT") assert(not visit and writes==2,"no display away from Sunrise desk")
x,y,z=-1627.09,-1796.64,5.33
step(54) press("ACCEPT") assert(not visit and writes==2,"Sunrise rejects incorrect interior")
room,otherRoom=635393,635393
startOrder(1) press("ACCEPT") assert(order=="v1|3|3|banshee|95000",order)
car=true step("NUMPAD6") assert(not shown,"car")
step() car=false x,y,z=-1648.77,-1728.66,5.31
room,otherRoom=317185,317185
npc=string.rep("b",16)
tick(20) tick(0.4) assert(not seller,"no row without L2")
target=npc tick(0.4) assert(seller==npc,"staff prompt on entity")
step("","",true) assert(shown and page=="staff" and not seller,"staff conversation")
press("DOWN") press("ACCEPT") assert(page=="staff" and string.find(note,"Parking Lot"),note)
press("ACCEPT") assert(page=="display","staff stock")
press("CANCEL") assert(page=="staff","back to staff")
press("ACCEPT") tick(0.5) press("ACCEPT") press("DOWN") exists=false press("ACCEPT")
assert(writes==3 and not shown,"no charge after despawn")
exists=true speed=2 step("NUMPAD6") assert(not shown,"walking passerby")
speed=0 protected=true step("NUMPAD6") assert(not shown,"mission NPC")
protected=false facing=-1 step("NUMPAD6") assert(not shown,"behind player")
facing=1 otherRoom=12 step("NUMPAD6") assert(not shown,"through wall")
step() room=0 otherRoom=0 tick(3) tick(1) assert(not seller,"no automatic street NPC")
label="Customer" step("NUMPAD6") assert(not shown,"no manual override outside")
label="STAFF MEMBER"
step("NUMPAD6") assert(not page,"no manual selection outside")
press("ACCEPT") assert(not visit and writes==3,"no preview outdoors")
room=317185 otherRoom=room startOrder(3) press("ACCEPT")
assert(writes==4 and order=="v1|4|2|sultan|5400","Sultan at Marlin")
room=317185 otherRoom=room x,y,z=-1648.77,-1728.66,5.31
local function inspect()
 step() tick(20) step(54) press("ACCEPT") tick(0.5)
 assert(visit and not shown and visit.serial==4 and writes==4,"no charge")
end
inspect() step("NUMPAD9") assert(not visit and not page and string.find(order,"|x|"),"reset")
inspect() mission=true tick(0.4) assert(not visit,"mission closes display") mission=false
inspect() room=0 tick(0.4) assert(not visit,"leave interior") room=317185
inspect() step(86) target=nil y=-1736 facing=-1 tick(0.4) assert(not visit and not shown and writes==4,"finish away")
target=npc y=-1728.66 facing=1
inspect() unload("reload") assert(not visit and string.find(order,"|x|"),"unload")
checkMap(0)
assert(next(labels)==nil,"remove map resources on unload")
startOrder(1) press("ACCEPT") assert(order=="v1|5|2|primo|1800" and writes==5,"serial across visits")
-- Every shop requires a live employee. Simulate both observed staff roles,
-- a second position away from the desk, and movement during the preview.
local staffAreas={1086875413,-1677000817,1355606292,-630371579}
for i,branch in sites do
    local desk=branch.desk
    x,y,z=desk.x+6,desk.y-3,desk.z
    room=desk.room or 123456 otherRoom=room
    area=staffAreas[i] labelId=0 label="" speed=1.35
    local employee=npc
    target=nil npc=nil lt=0.9 step() tick(20) step(54)
    assert(not seller and not page and not visit,"no unattended catalogue "..i)
    npc=employee target=customer step() tick(1) step(54)
    assert(not seller and not page,"explicit customer veto "..i)
    target=npc labelId=-2 label="Visitor" step(54)
    assert(not page and not seller,"visitor inside assigned area "..i)
    label="Valet" step(54) assert(page=="staff" and talking==npc,"any affiliated job "..i)
    press("CANCEL")
    label="Manager" area=staffAreas[i%4+1]
    step() tick(1) step(54) assert(not seller and not page,"wrong business "..i)
    area=staffAreas[i] labelId=0 role=1998298909
    target=nil step() tick(1)
    assert(seller==npc,"LT with nearby employee without native focus "..i)
    step("","",true) lt=0 step()
    assert(page=="staff" and talking==npc,"nearby employee Y "..i)
    press("ACCEPT") tick(0.5)
    assert(visit and visit.branch==i and visit.ready,"preview from employee "..i)
    if i==4 then assert(string.match(order,"|uber$"),"Ubermacht preview") end
    offset=7 facing=-1 tick(0.5)
    assert(visit and visit.ready,"employee may keep walking "..i)
    area=0 tick(0.5)
    assert(not visit and not page and writes==5,"lost affiliation "..i)
    offset=0 facing=1 role=3680381504 speed=0
    target=npc area=staffAreas[i] step() tick(1) step(54)
    assert(page=="staff","other employee role "..i)
    room=0 otherRoom=0 tick(1)
    assert(not page and not visit and not conversation,"left showroom "..i)
    room=desk.room or 123456 otherRoom=room
    area=0 labelId=-2 label="Receptionist" step(54)
    assert(page=="staff","named employee "..i)
    press("CANCEL")
    area=staffAreas[i] labelId=0
    startOrder(1) area=staffAreas[i%4+1] press("ACCEPT")
    assert(writes==5 and not page,"employee reassigned before purchase "..i)
end
area=0 target=npc label="Staff Member" labelId=-2
local total=0
local function standAtDesk(i,branch)
 room=branch.desk.room or 123456
 otherRoom=room
 if i==2 then x,y,z=-1648.77,-1728.66,5.31
 elseif i==3 then x,y,z=-1627.09,-1796.64,5.33
 else x,y,z=branch.x,branch.y,branch.z end
end
for i,branch in sites do
 standAtDesk(i,branch)
 for j,carInfo in branch.stock do
    step() tick(20) startOrder(j)
    assert(choice==j and site==i)
    press("ACCEPT")
    total+=1
    assert(order==string.format("v1|%d|%d|%s|%d",5+total,i,carInfo[1],carInfo[3]),order)
 end
end
assert(total==82 and writes==87)
-- Every filtered order must keep the original ID and price, including after Back.
for i,branch in sites do
 standAtDesk(i,branch)
 local seen={}
 assert(#branch.groups==6 and #branch.groups[1].items==#branch.stock)
 assert(branch.groups[6].name=="Motorcycles" and #branch.groups[6].items==(if i==2 then 5 elseif i==4 then 1 else 4))
 for groupNo,group in branch.groups do
    if groupNo==1 then continue end
    for pos,j in group.items do
       local carInfo=branch.stock[j]
       assert(not seen[j] and carInfo[4]==group.name)
       seen[j]=true
       step() tick(20) step(54) press("ACCEPT")
       for k=2,groupNo do press("DPAD_DOWN") end
       for k=2,pos do press("DPAD_RIGHT") end
       tick(0.5)
       assert(visit.ready and visit.model==carInfo[1] and choice==j and browser.positions[groupNo]==pos)
       assert(Draw.count()<360,"group HUD limit")
       Input.set_device("keyboard") tick(0.1)
       assert(Draw.count()<360,"keyboard HUD limit "..carInfo[1])
       press("ACCEPT") assert(page=="order")
       press("CANCEL") tick(0.5)
       assert(visit and browser.group==groupNo and choice==j and visit.model==carInfo[1],"resume after Back")
       press("ACCEPT") press("DOWN") press("ACCEPT")
       total+=1
       assert(order==string.format("v1|%d|%d|%s|%d",5+total,i,carInfo[1],carInfo[3]),"filtered order "..order)
    end
 end
end
assert(total==164 and writes==169)
return "OK - four named car pins, repair, reload, 76 vehicles, 82 listings in All and filtered (164 simulated orders), four physical showrooms, moving employees, business areas, customer and empty-room rejection, controller categories, native controls, keyboard, category memory, wraparound, same-model reuse, HUD, staff, GPS, loading and cancellation"
`
try{console.log(await vm.loadstring(src,'test',true)())}catch(e){console.error(e.message);process.exitCode=1}finally{vm.destroy()}
