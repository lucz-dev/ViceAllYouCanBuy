-- Vice All you Can Buy per GTA VI 1.0.2.1 / VISE 0.7.1. Solo modalità storia.
-- L2 + Y / Triangolo o 6 = parla al venditore, 8 = GPS, 9 = chiudi.
local Draw = require("ui_kit_draw")
local Menu = require("list_menu_helpers")
local Input = require("ui_kit_input")
local Game = require("ui_kit_game")
-- Posizioni indicative dal catalogo POI VISE. I prezzi sono in dollari interi.
-- Marlin Motors, confirmed with two salespeople. Sunrise has a different area.
local MARLIN_AREA=-1677000817
local sites = {
    {name="Status Auto Imports", x=-587.60, y=1457.00, z=5.00,
     desk={x=-588.00,y=1477.14,z=3.07,room=389633,area=1086875413,zeroAreaCounter=true}, stock={
        {"comet7", "Pfister Comet S2", 165000, "Sports"},
        {"growler", "Pfister Growler", 115000, "Sports"},
        {"cypher", "Ubermacht Cypher", 62000, "Sports"},
        {"schafter3", "Benefactor Schafter V12", 49000, "Luxury"},
        {"drafter", "Obey 8F Drafter", 58500, "Sports"},
        {"tailgater2", "Obey Tailgater S", 67000, "Luxury"},
        {"astron", "Pfister Astron", 79000, "Luxury"},
        {"neon", "Pfister Neon", 102000, "Luxury"},
        {"paragon", "Enus Paragon", 149000, "Luxury"},
        {"carbonizzare", "Grotti Carbonizzare", 188000, "Sports"},
        {"tempesta", "Pegassi Tempesta", 265000, "Supercars"},
        {"emerus", "Progen Emerus", 425000, "Supercars"},
        {"italirsx", "Grotti Itali RSX", 214000, "Sports"},
        {"windsor2", "Enus Windsor Drop", 176000, "Luxury"},
        {"baller2", "Gallivanter Baller", 45500, "SUVs"},
        {"landstalker2", "Dundreary Landstalker XL", 57500, "SUVs"},
        {"aleutian", "Vapid Aleutian", 69500, "SUVs"},
        {"cavalcade3", "Albany Cavalcade XL", 89500, "SUVs"},
        {"baller8", "Gallivanter Baller ST-D", 112000, "SUVs"},
        {"dubsta", "Benefactor Dubsta", 129000, "SUVs"},
        {"jubilee", "Enus Jubilee", 249000, "SUVs"},
        {"carbonrs", "Nagasaki Carbon RS", 18500, "Motorcycles"},
        {"double", "Dinka Double-T", 8900, "Motorcycles"},
        {"fcr", "Ubermacht FCR 1000", 11200, "Motorcycles"},
        {"esskey", "Pegassi Esskey", 7200, "Motorcycles"},
    }},
    {name="Marlin Motors", x=-1646.20, y=-1745.40, z=5.50,
     desk={x=-1648.77,y=-1727.06,z=5.31,area=MARLIN_AREA,room=317185}, stock={
        {"primo", "Albany Primo", 1800, "Sedans"},
        {"futo", "Karin Futo", 3200, "Sports"},
        {"sultan", "Karin Sultan", 5400, "Sports"},
        {"asterope2", "Karin Asterope GZ", 4100, "Sedans"},
        {"impaler5", "Declasse Impaler SZ", 4800, "Sedans"},
        {"minivan", "Vapid Sojourn", 6100, "Utility"},
        {"ruiner", "Imponte Ruiner", 7300, "Sports"},
        {"penumbra", "Maibatsu Penumbra", 8500, "Sports"},
        {"bison", "Bravado Bison", 9900, "Utility"},
        {"granger", "Declasse Granger", 12400, "Utility"},
        {"fr36", "Fathom FR36", 14500, "Sports"},
        {"sugoi", "Dinka Sugoi", 19800, "Sports"},
        {"emperor", "Albany Emperor", 1500, "Sedans"},
        {"stanier", "Vapid Stanier", 2900, "Sedans"},
        {"intruder", "Karin Intruder", 5100, "Sedans"},
        {"youga2", "Bravado Youga '74", 3900, "Utility"},
        {"dorado", "Bravado Dorado", 7800, "Utility"},
        {"mesa", "Canis Mesa", 11600, "Utility"},
        {"vivanite", "Karin Vivanite", 18400, "Utility"},
        {"bobcatxl", "Vapid Bobcat XL", 3400, "Pickups"},
        {"rebel", "Karin Rebel", 4900, "Pickups"},
        {"riata", "Vapid Riata", 17800, "Pickups"},
        {"sanchez", "Maibatsu Sanchez", 2400, "Motorcycles"},
        {"manchez", "Maibatsu Manchez", 3600, "Motorcycles"},
        {"cliffhanger", "Western Cliffhanger", 4500, "Motorcycles"},
        {"esskey", "Pegassi Esskey", 7200, "Motorcycles"},
        {"double", "Dinka Double-T", 8900, "Motorcycles"},
    }},
    {name="Sunrise Autos", x=-1638.50, y=-1787.70, z=5.60,
     desk={x=-1627.09,y=-1795.04,z=5.33,area=1355606292,room=635393}, stock={
        {"banshee", "Bravado Banshee", 95000, "Sports"},
        {"buffalo", "Bravado Buffalo", 22000, "Muscle"},
        {"dominator", "Vapid Dominator", 37000, "Muscle"},
        {"tulip", "Declasse Tulip", 16500, "Classics"},
        {"phoenix", "Imponte Phoenix", 24500, "Classics"},
        {"vamos", "Declasse Vamos", 29000, "Classics"},
        {"hermes", "Albany Hermes", 33500, "Classics"},
        {"coquette", "Invetero Coquette", 46500, "Sports"},
        {"gauntlet4", "Bravado Gauntlet Hellfire", 63500, "Muscle"},
        {"vstr", "Albany V-STR", 74500, "Muscle"},
        {"vigero3", "Declasse Vigero ZX", 82000, "Muscle"},
        {"coquette2", "Invetero Coquette '64", 105000, "Classics"},
        {"coquette4", "Invetero Coquette D10", 137500, "Sports"},
        {"picador", "Cheval Picador", 13900, "Muscle"},
        {"buccaneer", "Albany Buccaneer", 21500, "Muscle"},
        {"chino", "Vapid Chino", 26000, "Classics"},
        {"hustler", "Vapid Hustler", 42500, "Classics"},
        {"infernus2", "Pegassi Infernus '96", 195000, "Supercars"},
        {"furia", "Grotti Furia", 315000, "Supercars"},
        {"zorrusso", "Pegassi Zorrusso", 372000, "Supercars"},
        {"thrax", "Truffade Thrax", 485000, "Supercars"},
        {"avarus", "LCC Avarus", 13750, "Motorcycles"},
        {"zombieb", "Western Zombie Bobber", 15600, "Motorcycles"},
        {"cliffhanger", "Western Cliffhanger", 4500, "Motorcycles"},
        {"fcr", "Ubermacht FCR 1000", 11200, "Motorcycles"},
    }},
    -- The showroom polygon (0x37B4B6E4) links to staff area 0xDA6D4B05. Detect the interior at runtime.
    {name="Übermacht Dealers", x=-1625.10, y=-1876.80, z=5.30,
     desk={x=-1625.10,y=-1876.80,z=5.30,dynamic=true,area=-630371579}, stock={
        {"cypher", "Ubermacht Cypher", 62000, "Sports"},
        {"sentinelclassic2", "'85 Ubermacht Sentinel", 32000, "Classics"},
        {"zion2", "Ubermacht APOC", 48000, "Coupes"},
        {"reblagts", "Ubermacht Rebla GTS", 89000, "SUVs"},
        {"fcr", "Ubermacht FCR 1000", 11200, "Motorcycles"},
    }},
}
-- Each group stores original inventory indices. A filtered position is never
-- used as a model ID or to look up a purchase price.
for _,branch in sites do
    local groups={{name="All vehicles",items={}}}
    local byName={}
    for index,car in branch.stock do
        table.insert(groups[1].items,index)
        local name=car[4]
        if not byName[name] then
            local group={name=name,items={}}
            table.insert(groups,group)
            byName[name]=group
        end
        table.insert(byName[name].items,index)
    end
    branch.groups=groups
end
local browser=nil
local site, choice, page = nil, nil, nil
local elapsed, scan, nextPrompt, nextOrder = 0, 0, 0, 0
local lastSite, suppressed = nil, nil
local seller, talking, held = nil, nil, false
local nextStaffError = 0

local function message(text)
    vise.log("[Vice All you Can Buy] " .. text)
    local ui = vise.gameui
    if ui and ui.available() then
        local id, reason = ui.notice("tip", "", text, nil, 4)
        if type(id) ~= "number" then vise.log(tostring(reason)) end
    end
end

local function cash(n)
    local s = string.format("%d", n)
    while true do
        local t, count = string.gsub(s, "^(%d+)(%d%d%d)", "%1,%2")
        if count == 0 then return "$" .. s end
        s = t
    end
end

local function playing()
    local ok, busy = pcall(function() return vise.story.is_mission_active() end)
    if ok and type(busy)=="boolean" then return not busy end
    if vise.gameui and vise.gameui.mission_flag then
        ok, busy = pcall(vise.gameui.mission_flag)
        return ok and busy == false
    end
    return false
end

local function inShowroom(d,room,x,y,z)
    if type(room)~="number" or room<=0 or (not d.dynamic and room~=d.room) then return false end
    local radius=if d.dynamic then 24 else 32
    return (x-d.x)^2+(y-d.y)^2<=radius^2 and math.abs(z-d.z)<=4
end

local function locate()
    local native = vise.native.call
    local ok, ped = pcall(native, "PLAYER::PLAYER_PED_ID", "->h")
    if not ok or type(ped) ~= "string" or ped == string.rep("\0",16) then return nil end
    local valid, x,y,z = pcall(native,"ENTITY::GET_ENTITY_COORDS","h,b->v3",ped,true)
    if not valid or type(x)~="number" or type(y)~="number" or type(z)~="number" then return nil end
    -- Map pins point at the street. Prefer a measured interior even at the back of the shop.
    local room=native("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32",ped)
    for i,d in sites do
        if inShowroom(d.desk,room,x,y,z) then return i,ped,room end
    end
    local best, range = nil, 20*20
    for i, d in sites do
        local dist=(x-d.x)^2+(y-d.y)^2
        if dist <= range and math.abs(z-d.z)<=6 then best,range=i,dist end
    end
    return best,ped
end

-- VISE owns these native blips for the lifetime of this script. Keep the order
-- mailbox free of map data and leave the player's current GPS route alone.
local mapLoaded, GameUI = pcall(require, "game_ui")
local carSprite = 0x682549AA -- BLIP_CAR
local vehicleStyle = 0xE87FC040 -- BLIP_STYLE_GARAGE_FOR_SALE
local pauseOnly = 0xB170E8AF -- BLIP_MODIFIER_PAUSE_MAP_ONLY
local markers = {retry=1.5, ids={}, reported=false}

local function mapLog(text)
    vise.log("[Vice All you Can Buy] Map: "..text)
end

if not mapLoaded then mapLog("game_ui module unavailable: "..tostring(GameUI)) end

local function visibility(pin)
    local ok,result=pcall(vise.native.call,"MAP::BLIP_ADD_MODIFIER","i32,u32->b",pin.id,pauseOnly)
    pin.applied=ok and result==true
end

local function verifyPin(map,d,pin)
    -- DOES_BLIP_EXIST is owner-scoped. Verify by coordinates first, after
    -- the game's deferred registration. Never duplicate an uncertain handle.
    local ok,x,y,z=pcall(vise.native.call,"MAP::GET_BLIP_COORDS","i32->v3",pin.id)
    if not ok or type(x)~="number" or type(y)~="number" or type(z)~="number" then return end
    if x==0 and y==0 and z==0 then
        local known,exists=pcall(vise.native.call,"MAP::DOES_BLIP_EXIST","i32->b",pin.id)
        if not known or exists~=false then return end
        pin.misses+=1
        if pin.misses<2 then return end
        mapLog(d.name.." lost handle "..pin.id..", replacing")
        map.remove_blip(pin.id)
        return true
    end
    pin.misses=0
    if math.abs(x-d.x)>2 or math.abs(y-d.y)>2 then
        if not pin.warned then mapLog(d.name.." unexpected coordinates "..x..", "..y) pin.warned=true end
        return
    end
    if not pin.verified then
        if not pin.applied then visibility(pin) end
        mapLog(string.format("%s handle=%d readback=%.2f,%.2f pause_map=%s",d.name,pin.id,x,y,tostring(pin.applied)))
        pin.verified=true
    end
end

local function updateDealers()
    -- GameUI.update also polls the list menu. Run only on ticks on which
    -- our sales/GPS menu is closed, so one input is consumed exactly once.
    local bridge=vise.gameui
    local generation=if bridge and bridge.generation then bridge.generation() else 0
    if markers.generation~=nil and generation~=markers.generation then
        GameUI.close_all()
        markers={retry=elapsed+1, ids={}, reported=false}
    end
    markers.generation=generation
    GameUI.update()
    if elapsed<markers.retry then return end
    markers.retry=elapsed+0.5
    if not bridge or not bridge.available() or not GameUI.capabilities.text_keys then return end
    local _,ped=locate()
    if not ped then return end
    local map=GameUI.map
    for i,d in sites do
        local pin=markers.ids[i]
        if pin and verifyPin(map,d,pin) then markers.ids[i]=nil end
        if not markers.ids[i] then
            -- map.poi returns a registry index. Only map.blip returns the
            -- actual handle accepted by the modifier and coordinate natives.
            local coords={x=d.x,y=d.y,z=d.z}
            local id,reason=map.blip(coords,{text=d.name,style=vehicleStyle,sprite=carSprite})
            if id then
                local created={id=id,misses=0}
                markers.ids[i]=created
                visibility(created)
                mapLog(string.format("%s requested handle=%d at %.2f, %.2f",d.name,id,d.x,d.y))
            else
                if not markers.reported then mapLog(d.name.." pending: "..tostring(reason)) end
                markers.retry=elapsed+3
            end
        end
    end
    markers.reported=true
end

local function pollInterface()
    if Menu.is_open() or not mapLoaded then return Menu.update() end
    local ok,reason=pcall(updateDealers)
    if not ok then
        mapLoaded=false
        mapLog("map unavailable, GPS still active: "..tostring(reason))
    end
    return nil,nil
end

local function walking(ped)
    if not ped then return false end
    local ok, seated = pcall(vise.native.call,"PED::IS_PED_IN_ANY_VEHICLE","h,b,b,b->b",ped,true,false,false)
    return ok and seated==false
end

-- Staff are attached to a business area. The generic ped role is also used by customers.
local staffNames = {
    ["staff"]=true, ["staff member"]=true, ["employee"]=true, ["manager"]=true,
    ["salesperson"]=true, ["sales associate"]=true, ["receptionist"]=true,
    ["attendant"]=true, ["clerk"]=true, ["mechanic"]=true, ["security guard"]=true,
    ["membro del personale"]=true, ["commesso"]=true, ["commessa"]=true,
    ["dipendente"]=true, ["responsabile"]=true, ["venditore"]=true, ["venditrice"]=true,
    ["meccanico"]=true, ["meccanica"]=true, ["guardia di sicurezza"]=true,
}

-- An area assignment covers every job title, but never override a visitor label.
local visitorNames = {
    customer=true, client=true, guest=true, visitor=true, shopper=true, patron=true,
    civilian=true, bystander=true, passerby=true, pedestrian=true,
    cliente=true, ospite=true, visitatore=true, visitatrice=true, passante=true, civile=true,
}

local function staffLabel(npc)
    local call=vise.native.call
    local id=call("ENTITY::_GET_ENTITY_LABEL_HASH","h->i32",npc)
    if type(id)~="number" or id==0 or id==-1 then return "" end
    local out=buffer.create(256)
    local n=call("VISE::_GET_TEXT_LABEL","u32,buf,i32->i32",bit32.band(id,0xffffffff),out,256)
    if type(n)~="number" or n<=0 or n>=256 then return "" end
    local text=string.lower(buffer.readstring(out,0,n))
    return string.match(string.gsub(text,"%s+"," "),"^%s*(.-)%s*$")
end

local function belongsToDealer(desk,npc,a,b,c,diagnose)
    local call=vise.native.call
    local area=call("PED::_GET_ROLE_AREA_AMBIENT_TYPE_OF_PED","h->i32",npc)
    local label=staffLabel(npc)
    if diagnose then
        vise.log("[Vice All you Can Buy] NPC label='"..label.."' area="..tostring(area).." expected="..desk.area)
    end
    -- A customer label or an assignment to another business always wins.
    if visitorNames[label] then return false end
    if area==desk.area then return true end
    if area~=0 then return false end
    if label~="" then return staffNames[label]==true end
    -- One previously observed Status clerk sometimes has neither label nor area.
    return desk.zeroAreaCounter==true and (a-desk.x)^2+(b-desk.y)^2<=1.45^2 and math.abs(c-desk.z)<=0.65
        and call("PED::_GET_PED_ROLE","h->u32",npc)==3680381504
        and call("PED::_GET_PED_INTERACTION_PERSONALITY","h->i32",npc)==-1105017035
end

local STAFF_REACH=6.0
local conversation=nil
local function staffValid(index,ped,npc,ongoing,diagnose)
    if not sites[index] or not ped or not npc or ped==npc then return false end
    local call=vise.native.call
    if not call("ENTITY::DOES_ENTITY_EXIST","h->b",npc)
        or call("PED::IS_PED_A_PLAYER","h->b",npc)
        or not call("PED::IS_PED_HUMAN","h->b",npc)
        or call("ENTITY::IS_ENTITY_DEAD","h->b",npc)
        or call("ENTITY::IS_ENTITY_DEAD","h->b",ped)
        or call("ENTITY::IS_ENTITY_A_MISSION_ENTITY","h->b",npc)
        or not walking(npc) then return false end
    local room=call("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32",ped)
    if room~=call("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32",npc) then return false end
    local x,y,z=call("ENTITY::GET_ENTITY_COORDS","h,b->v3",ped,true)
    local a,b,c=call("ENTITY::GET_ENTITY_COORDS","h,b->v3",npc,true)
    local desk=sites[index].desk
    if not inShowroom(desk,room,x,y,z) or not inShowroom(desk,room,a,b,c) then return false end
    if ongoing then
        -- The employee may resume walking during a preview. The player must stay at the original interaction.
        local start=conversation
        if not start or start.ped~=ped or start.room~=room or npc~=talking
            or (x-start.x)^2+(y-start.y)^2>4^2 or math.abs(z-start.z)>1.9 then return false end
    else
        local dx,dy=a-x,b-y
        local d=math.sqrt(dx*dx+dy*dy)
        local fx,fy=call("ENTITY::GET_ENTITY_FORWARD_VECTOR","h->v3",ped)
        if d<=0.15 or d>STAFF_REACH or math.abs(c-z)>=1.9 or dx*fx+dy*fy<=d*0.55
            or call("ENTITY::GET_ENTITY_SPEED","h->f32",npc)>1.9 then return false end
    end
    return belongsToDealer(desk,npc,a,b,c,diagnose)
end

local lastFocus=nil
local function inspectNpc(ped,npc,focused)
    local call=vise.native.call
    local x,y,z=call("ENTITY::GET_ENTITY_COORDS","h,b->v3",ped,true)
    local a,b,c=call("ENTITY::GET_ENTITY_COORDS","h,b->v3",npc,true)
    local function read(name,sig,who)
        local ok,value=pcall(call,name,sig,who or npc)
        return if ok then tostring(value) else "?"
    end
    vise.log(string.format("[Vice All you Can Buy] %s pos=%.2f,%.2f,%.2f dist=%.2f role=%s area=%s type=%s interiors=%s/%s mission=%s speed=%s",
        if focused then "target" else "nearest",a,b,c,math.sqrt((x-a)^2+(y-b)^2+(z-c)^2),
        read("PED::_GET_PED_ROLE","h->u32"),read("PED::_GET_ROLE_AREA_AMBIENT_TYPE_OF_PED","h->i32"),
        read("PED::_GET_PED_INTERACTION_PERSONALITY","h->i32"),
        read("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32",ped),read("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32"),
        read("ENTITY::IS_ENTITY_A_MISSION_ENTITY","h->b"),read("ENTITY::GET_ENTITY_SPEED","h->f32")))
end

local function findStaff(index,ped,manual,holdingLT)
    if not sites[index] or not ped then return nil end
    local call=vise.native.call
    local out=buffer.create(16)
    -- Story mode interaction slot.
    -- Se il giocatore guarda un cliente, non scegliere il commesso accanto.
    local focused=call("PLAYER::GET_PLAYER_INTERACTION_TARGET_ENTITY","i32,buf,b,b->b",0,out,false,true)
    if focused then
        if not call("ENTITY::IS_ENTITY_A_PED","h->b",buffer.readstring(out,0,16)) then return nil end
    else
        if not manual and not holdingLT then lastFocus=nil return nil end
        local x,y,z=call("ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS","h,v3->v3",ped,0,STAFF_REACH*0.55,0)
        if not call("PED::GET_CLOSEST_PED","v3,f32,b,b,buf,b,b,b,b->b",
            x,y,z,STAFF_REACH*0.85,true,true,out,false,false,false,false) then
            if manual then vise.log("[Vice All you Can Buy] "..sites[index].name.." - no NPC in front of player") end
            return nil
        end
    end
    local npc=buffer.readstring(out,0,16)
    if npc==string.rep("\0",16) then return nil end
    local diagnose=manual or lastFocus~=npc
    if diagnose and call("ENTITY::DOES_ENTITY_EXIST","h->b",npc) then
        pcall(inspectNpc,ped,npc,focused)
        lastFocus=npc
    end
    if staffValid(index,ped,npc,false,diagnose) then
        if diagnose then vise.log("[Vice All you Can Buy] Staff accepted at "..sites[index].name) end
        return npc
    end
    if manual then vise.log("[Vice All you Can Buy] "..sites[index].name.." - NPC rejected by staff checks") end
    return nil
end

local function stillHere(index,ped,npc)
    local ok,valid=pcall(staffValid,index,ped,npc,true)
    return ok and valid
end

local function clearPoint()
    seller=nil
    held=false
    -- L'eventuale backend overlay conserva l'ultimo frame fino al successivo.
    if Draw.backend()=="overlay" then
        Draw.begin_frame(0)
        Draw.end_frame()
    end
end

-- The inspection lease never enters the purchase parser. Preserve its serial
-- across inspections and script reloads, even when the last visit was cancelled.
local visit=nil
local bridge=false
if vise.events then
    vise.events.on("vice:reply",function(data)
        if data=="pong" then bridge=true return end
        local v=visit
        if not v or type(data)~="string" then return end
        if data=="spawned|"..v.id.."|"..v.model then
            vise.log(string.format("[Vice All you Can Buy] Vehicle placed %s session=%d selection-to-spawn-ack=%.0fms",v.model,v.id,(elapsed-v.started)*1000))
        end
        if data=="ready|"..v.id.."|"..v.model then v.placed=true bridge=true end
        if data=="closed|"..v.id then v.closed=true end
    end)
end
Game.install({hooks={},busy=function() return visit~=nil end})
local session=0
local function serial(previous)
    return tonumber(string.match(tostring(previous),"^v[123]|(%d+)|")) or 0
end

local function sendVisit(v,mode,turn,pitch)
    v.beat+=1
    local data=string.format("v3|%d|%d|%s|%s|%d|%d|%d|%d",v.serial,v.id,v.model,mode,turn,pitch,0,v.beat)
    if mode=="o" and v.ahead then data..=":"..v.ahead end
    if v.branch==1 then data..="|status" elseif v.branch==3 then data..="|sunrise" elseif v.branch==4 then data..="|uber" end
    if not vise.events then return false end
    vise.events.emit("vice:request",data)
    -- Only persist the session number at exit, never write stick samples or selections.
    if mode=="x" then vise.storage.set("order",data) end
    v.sent,v.turn,v.pitch,v.last=mode,turn,pitch,elapsed
    return true
end

local function stopVisit()
    local v=visit
    if not v then return end
    visit=nil
    if v.physical then
        pcall(sendVisit,v,"x",0,0)
        vise.log("[Vice All you Can Buy] End inspection "..v.id)
    end
    clearPoint()
end
if vise.on_unload then pcall(vise.on_unload,stopVisit) end

local function reset()
    stopVisit()
    Menu.close()
    browser=nil
    page,site,choice,talking,conversation=nil,nil,nil,nil,nil
    nextPrompt=elapsed+0.35
    clearPoint()
end

-- Le coordinate del kit VISE sono normalizzate su 1080 unità verticali.
-- La riga occupa lo spazio sopra Greet e Taunt nel layout HUD standard.
local function vehicleRow(dt)
    Draw.begin_frame(dt)
    local x,y=Draw.width()-54,865
    local text="ASK ABOUT VEHICLES"
    local opts={face="condensed",size=Draw.cap_size(20,"condensed"),capline=true,
        align="right",color={0,0,0,0.96}}
    for _,offset in {{-1.6,0},{1.6,0},{0,-1.6},{0,1.6}} do
        Draw.text(text,x-26+offset[1],y-10+offset[2],opts)
    end
    opts.color={255,255,255,1}
    Draw.text(text,x-26,y-10,opts)
    Draw.icon("btn_y",x-16,y-16,32,32,opts.color)
    Draw.end_frame()
end

local function extraDown()
    if vise.input.pad_is_down and vise.input.pad_is_down("Y") then return true end
    -- Azione Y/Triangolo nelle tre famiglie di input del kit VISE.
    for _,action in {0xD596CFB0,0x771D6E13,0x7C0162C0} do
        if vise.native.call("PAD::IS_CONTROL_PRESSED","i32,u32->b",0,action) then return true end
    end
    return false
end

local function screenSize()
    local w,h=buffer.create(8),buffer.create(8)
    if pcall(vise.native.call,"GRAPHICS::GET_ACTUAL_SCREEN_RESOLUTION","buf,buf->",w,h) then
        Draw.set_screen(buffer.readi32(w,0),buffer.readi32(h,0))
    end
end

local function rowPressed(index,npc,dt)
    local first=seller~=npc
    if first then screenSize() end
    vehicleRow(dt)
    if first then
        vise.log("[Vice All you Can Buy] "..sites[index].name.." - L2 ASK ABOUT VEHICLES, UI="..tostring(Draw.backend()))
    end
    local down=extraDown()
    local pressed=not first and down and not held
    seller,held=npc,down
    return pressed
end

local function show(kind,rows,highlight)
    local ok,err=Menu.open(rows,{highlight=highlight or 1})
    if ok then
        page=kind
        return
    end
    reset()
    vise.log("[Vice All you Can Buy] " .. tostring(err))
    message("Menu unavailable.")
end

local function speak(index,npc,ped,room)
    if not npc or not sites[index] then return end
    if not conversation then
        if not ped or not room then return end
        local x,y,z=vise.native.call("ENTITY::GET_ENTITY_COORDS","h,b->v3",ped,true)
        conversation={ped=ped,room=room,x=x,y=y,z=z}
    end
    clearPoint()
    browser=nil
    site,talking=index,npc
    vise.log("[Vice All you Can Buy] "..sites[index].name.." - staff conversation, interior="..conversation.room)
    show("staff",{"View vehicles","How does delivery work?","Goodbye"})
end

-- Reuse the game's input atlas and condensed font used by ASK ABOUT VEHICLES.
local function hudLabel(text,x,y,size,compact)
    local opts={face="condensed",size=Draw.cap_size(size,"condensed"),capline=true,
        align="right",color={0,0,0,0.96},max_width=Draw.width()-120}
    -- One shadow for long keyboard hints keeps the full HUD within the sprite budget.
    if not compact then Draw.text(text,x-1.45,y-size/2-1.2,opts) end
    Draw.text(text,x+1.45,y-size/2+1.2,opts)
    opts.color={255,255,255,1}
    Draw.text(text,x,y-size/2,opts)
end

local function browseHud(v,dt)
    Draw.begin_frame(dt)
    local x,y=Draw.width()-54,Draw.height()-56
    local keyboard=Input.device()=="keyboard"
    local function row(label,button,key,second)
        if keyboard then
            hudLabel(label.."   ["..key.."]",x+16,y,19,true)
        else
            local right=x+16
            local function icon(id)
                local w,h=Draw.button_size(id,32)
                Draw.icon(id,right-w,y-h/2,w,h,{255,255,255,1})
                right-=w+6
            end
            if second then icon(second) end
            icon(button)
            hudLabel(label,right-5,y,20)
        end
        y-=45
    end
    row("BACK","btn_b","BACKSPACE")
    if v.ready then row("BUY","btn_a","ENTER") end
    if v.physical and v.ready then
        row("ORBIT","btn_rs","ARROWS")
    end
    row("VEHICLE","btn_dpad_left","Q / E","btn_dpad_right")
    row("CATEGORY","btn_dpad_up","W / S","btn_dpad_down")
    local car=sites[site].stock[choice]
    local group=sites[site].groups[browser.group]
    local position=browser.positions[browser.group]
    local status=string.format("%s   %02d/%02d",string.upper(group.name),position,#group.items)
    if not v.ready then status..="   LOADING" end
    hudLabel(status,x+16,y-9,17)
    hudLabel(string.upper(car[2]).."   "..cash(car[3]),x+16,y-45,23)
    Draw.end_frame()
end

-- Keep controller and keyboard aliases edge-triggered even when pressed together.
local function buttons()
    Game.next_tick()
    local back=Input.combo("dealer_back","BACK",{"B"})
    local accept=Input.combo("dealer_accept","RETURN",{"A"})
    local prev=Input.combo("dealer_left","Q",{"LB"})
    local nextCar=Input.combo("dealer_right","E",{"RB"})
    local left=Input.combo("dealer_prev",nil,{"DPAD_LEFT"})
    local right=Input.combo("dealer_next",nil,{"DPAD_RIGHT"})
    local up=Input.combo("dealer_up","W",{"DPAD_UP"})
    local down=Input.combo("dealer_down","S",{"DPAD_DOWN"})
    Input.block_game()
    local function delta(a,b)
        return if a==b then 0 elseif a then -1 else 1
    end
    return back,accept,delta(up,down),delta(left or prev,right or nextCar)
end

-- VISE has already removed the hardware dead zone. Preserve small corrections.
local function axis(a,neg,pos)
    local input=vise.input
    if input.is_down and input.is_down(neg) then Input.set_device("keyboard") return -72 end
    if input.is_down and input.is_down(pos) then Input.set_device("keyboard") return 72 end
    if math.abs(a)<=0.035 then return 0 end
    Input.set_device("pad")
    local t=math.clamp((math.abs(a)-0.035)/0.965,0,1)
    return math.sign(a)*math.max(1,math.round(100*t*(0.35+0.65*t)))
end
local function padAxis(name)
    return if vise.input.pad_axis then vise.input.pad_axis(name) or 0 else 0
end

local function selectCar(v,categoryStep,modelStep)
    local groups=sites[site].groups
    local state=browser
    state.group=(state.group-1+categoryStep)%#groups+1
    local group=groups[state.group]
    local pos=state.positions[state.group] or 1
    -- A diagonal press changes only the category. Remember the selection
    -- separately in each category, including when leaving confirmation.
    if categoryStep==0 then pos=(pos-1+modelStep)%#group.items+1 end
    state.positions[state.group]=pos
    choice=group.items[pos]
    local model=sites[site].stock[choice][1]
    vise.log(string.format("[Vice All you Can Buy] %s / %s %d/%d - %s",sites[site].name,group.name,pos,#group.items,model))
    local adjacent=(pos-1+(if modelStep<0 then -1 else 1))%#group.items+1
    v.ahead=if #group.items>1 then sites[site].stock[group.items[adjacent]][1] else nil
    if v.model==model then
        if v.physical then sendVisit(v,"o",0,0) end
        return
    end
    v.model=model
    v.placed,v.closed=false,false
    v.started=elapsed
    v.ready=not v.physical
    if v.physical then
        session+=1
        v.id,v.beat=session,0
        -- A retained camera alone cannot confirm the requested model.
        if vise.events and not bridge then vise.events.emit("vice:request","ping") end
        if not sendVisit(v,"o",0,0) then
            reset()
            message("Could not start inspection.")
            return
        end
    end
    vise.log("[Vice All you Can Buy] "..sites[site].name.." browse "..v.model.." session="..tostring(v.id))
end

local function beginVisit()
    local here,ped=locate()
    if not site or here~=site or not stillHere(site,ped,talking) or not playing() or not walking(ped) then reset() return end
    local previous=vise.storage.get("order")
    local v={physical=true,branch=site,serial=serial(previous),ped=ped,check=elapsed}
    if v.physical then
        local d=sites[site].desk
        v.room=vise.native.call("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32",ped)
        local x,y,z=vise.native.call("ENTITY::GET_ENTITY_COORDS","h,b->v3",ped,true)
        if not inShowroom(d,v.room,x,y,z) then
            reset()
            message("Ask a salesperson inside "..sites[here].name.." to see the vehicles.")
            return
        end
        session=math.max(session,v.serial*10000,tonumber(string.match(tostring(previous),"^v[23]|%d+|(%d+)|")) or 0)
    end
    Menu.close()
    page,visit="display",v
    screenSize()
    Input.set_device("pad")
    buttons() -- consume the press that opened the browser
    browser=browser or {group=1,positions={}}
    selectCar(v,0,0)
end

local function visitTick(v,dt)
    local back,accept,categoryStep,modelStep=buttons()
    local switching=categoryStep~=0 or modelStep~=0
    local call=vise.native.call
    if elapsed>=v.check or back or accept or switching then
        v.check=elapsed+0.25
        local here,ped=locate()
        if here~=site or ped~=v.ped or not playing() or not walking(ped)
            or call("ENTITY::IS_ENTITY_DEAD","h->b",ped)
            or (v.physical and call("INTERIOR::GET_INTERIOR_FROM_ENTITY","h->i32",ped)~=v.room)
            or not stillHere(site,ped,talking) then
            reset()
            message("Conversation ended. No order was placed.")
            return
        end
    end
    if back then
        stopVisit()
        speak(site,talking)
        return
    end
    if switching then
        selectCar(v,categoryStep,modelStep)
        if not visit then return end
    end
    if v.physical then
        local ok,gameplay=pcall(call,"CAMERA::IS_GAMEPLAY_CAM_RENDERING","->b")
        local confirmed=v.placed
        if not v.closed and ok and gameplay==false and confirmed then
            if not v.ready then vise.log(string.format("[Vice All you Can Buy] Camera ready %s session=%d selection-to-ready=%.0fms UI=%s",v.model,v.id,(elapsed-v.started)*1000,Draw.backend())) end
            v.ready=true
        elseif v.closed or v.ready or elapsed-v.started>20 or (vise.events and not bridge and elapsed-v.started>4) then
            stopVisit()
            speak(site,talking)
            message(if vise.events and not bridge then "Check the Vice shop events plugin." else "Inspection ended. No order was placed.")
            return
        end
        local turn,pitch=0,0
        if v.ready then
            turn=axis(padAxis("RX"),"LEFT","RIGHT")
            pitch=axis(padAxis("RY"),"DOWN","UP")
        end
        local idle=turn==0 and pitch==0
        local changed=turn~=v.turn or pitch~=v.pitch
        local wasIdle=v.turn==0 and v.pitch==0
        -- Limit events while dragging. Send touch and release immediately.
        if elapsed-v.last>=(if idle then 0.8 else 0.15)
            or (changed and (idle or wasIdle or elapsed-v.last>=0.03)) then
            if not sendVisit(v,"o",turn,pitch) then reset() message("Inspection interrupted.") return end
        end
    end
    if accept and v.ready and not switching then
        stopVisit()
        local car=sites[site].stock[choice]
        show("order",{"Go back","Buy "..car[2].."   "..cash(car[3])},1)
        return
    end
    browseHud(v,dt)
end

local function purchase()
    local index,ped=locate()
    if not index or index~=site or not walking(ped) or not playing() then
        reset()
        message("Purchase cancelled. Come back on foot outside a mission.")
        return
    end
    if not stillHere(index,ped,talking) then
        reset()
        message("The salesperson is no longer available. Order cancelled.")
        return
    end
    if elapsed < nextOrder then
        reset()
        message("Check your garage in My Vehicles before placing another order.")
        return
    end
    local car=sites[index].stock[choice]
    local previous=vise.storage.get("order")
    local seq=serial(previous)
    local order=string.format("v1|%d|%d|%s|%d",seq+1,index,car[1],car[3])
    reset()
    if vise.storage.set("order",order) then
        nextOrder=elapsed+15
        nextPrompt=elapsed+8
        message("Order sent. Wait for garage confirmation.")
    else
        message("Order not sent. Check the VISE log.")
    end
end

local function handle(event,row)
    local back=event=="back"
    if page~="gps" then
        local index,ped=locate()
        if index~=site or not walking(ped) or not playing() or not stillHere(index,ped,talking) then
            reset()
            message("Conversation ended. No order was placed.")
            return
        end
    end
    if page=="gps" then
        reset()
        local d=sites[row]
        if not back and d then
            local ok=pcall(vise.native.call,"HUD::_SET_NEW_WAYPOINT_AT_COORD","f32,f32,f32,i32->",d.x,d.y,d.z,0)
            message(if ok then "Destination: "..d.name else "GPS unavailable.")
        end
    elseif page=="staff" then
        if back or row==3 then reset() return end
        if row==2 then
            message("You need a free space in a personal garage. The Parking Lot is separate.")
            speak(site,talking)
        else
            beginVisit()
        end
    elseif page=="order" then
        if back or row~=2 then beginVisit() else purchase() end
    end
end

vise.log("[Vice All you Can Buy] Ready. L2 + Y or 6 for staff, 8 GPS, 9 close.")
vise.on_tick(function(dt)
    if not vise.native.available() then return end
    elapsed+=dt
    local event,row=pollInterface()
    local function key(n)
        return vise.input.just_pressed("NUMPAD"..n) or vise.input.just_pressed(48+tonumber(n))
    end
    if key("9") then
        suppressed=lastSite
        reset()
        return
    end
    if visit then
        local ok,err=pcall(visitTick,visit,dt)
        if not ok then
            pcall(Draw.end_frame)
            reset()
            vise.log("[Vice All you Can Buy] Inspection error "..tostring(err))
            message("Inspection closed. No order was placed.")
        end
        return
    end
    if event=="picked" or event=="back" then handle(event,row) return end
    if Menu.is_open() then
        if talking and elapsed>=scan then
            scan=elapsed+0.35
            local index,ped=locate()
            if index~=site or not stillHere(index,ped,talking) or not playing() or not walking(ped) then reset() return end
        end
        return
    end
    if key("8") then
        reset()
        show("gps",{sites[1].name,sites[2].name,sites[3].name,sites[4].name,"Close"})
        return
    end
    local ask=key("6")
    if not ask and elapsed<scan and not seller then return end
    local index,ped,insideRoom=locate()
    scan=elapsed+(if index then 0.08 else 0.35)
    if index~=lastSite then
        lastSite,suppressed,lastFocus=index,nil,nil
        clearPoint()
        if index then vise.log("[Vice All you Can Buy] Nearby: "..sites[index].name) end
    end
    if not index then
        if ask then message("Approach a salesperson at a dealership.") end
        return
    end
    if not walking(ped) or not playing() then
        clearPoint()
        if ask then message("Get out of the vehicle and try again outside a mission.") end
        return
    end
    if not ask and (suppressed==index or elapsed<nextPrompt) then return end
    if not insideRoom then
        if seller then clearPoint() end
        if ask then message("Go inside the dealership and approach an employee.") end
        return
    end
    local ok,npc=pcall(findStaff,index,ped,ask,padAxis("LT")>0.5)
    if not ok then
        if ask or elapsed>=nextStaffError then
            vise.log("[Vice All you Can Buy] NPC search: "..tostring(npc))
            nextStaffError=elapsed+15
        end
        npc=nil
    end
    if not npc then
        if seller then clearPoint() end
        if ask then message("Face a nearby dealership employee.") end
    elseif ask then
        speak(index,npc,ped,insideRoom)
    else
        local drawn,pressed=pcall(rowPressed,index,npc,dt)
        if not drawn then
            pcall(Draw.end_frame)
            clearPoint()
            nextPrompt=elapsed+5
            vise.log("[Vice All you Can Buy] L2 prompt error: "..tostring(pressed))
        elseif pressed then
            vise.log("[Vice All you Can Buy] Y pressed on salesperson")
            speak(index,npc,ped,insideRoom)
        end
    end
end)
