-- Vice All you Can Buy | story mode | Vice City Real Estate
-- Signal only the verified original tile. The plugin supplies missing prices.
-- The game handles controls, purchase confirmations, destinations and saves.
local APP, LABEL = 0x67158214, 0xBDE010D8
local phone, native = vise.gameui.phone, vise.native.call
local garages = {
    {0x3CE76600, "Mitchel Auto Center"},
    {0xD11302F8, "7th Avenue Garage"},
    {0x4035403B, "Vela Rota Drive Garage"},
    {0x846AE545, "Persistence Road Garage"},
    {0x7223969A, "Wyatt Motors"},
    {0x1D2920C4, "Bonita Court Garage"},
    {0x25797657, "Atlantic Court Garage"},
    {0x4B6DC92F, "Store n' Bolt"},
    {0x54B80379, "McClane Garage", true},
    {0x6B73F22B, "Port Gellhorn Station Garage", true},
    {0xBA1CA319, "Domestic Timbers", true},
    {0x3A65E599, "Paradise Garage", true},
    {0x72254FB4, "Thompson Court Garage", true},
    {0x242F09FB, "Diablo Roofing", true},
    {0xBB1C2BF6, "NE 15th Street Garage", true},
    {0xA5E222D4, "Caledonia Boulevard Garage", true},
    {0x03A8C82A, "Del Rio Boulevard Garage", true},
    {0x6A1E2FA5, "Southside Storage", true},
    {0x82398B06, "Shore Court Garage", true},
    {0x5F5294A6, "Scuttlebutt Drive Garage", true},
}
local function log(s) vise.log("[Vice Estates] "..s) end
-- Only empty stock cards need a texture. VISE holds these until script unload.
-- Load one per frame in free roam so opening the phone doesn't decode twelve PNGs.
local photos,photoQueue={},{}
for _,row in ipairs(garages) do
    if row[3] then table.insert(photoQueue,row[1]) end
end
local nextPhoto,photoCount,retryAt,timer=1,0,0,0
local retried=false
local function loadPhoto(dt)
    if not vise.gameui.picture_load or not vise.native.available or not vise.native.available() then return end
    retryAt-=dt
    if retryAt>0 then return end
    local playerOk,ped=pcall(native,"PLAYER::PLAYER_PED_ID","->h")
    if not playerOk or not ped or ped==0 or (vise.native.handle_valid and not vise.native.handle_valid(ped)) then
        retryAt=0.5
        return
    end
    local id=photoQueue[nextPhoto]
    if not id then return end
    local slug=string.format("%08x",id)
    local file=if id==0x242F09FB then "pt-diablo-roofing" else slug
    local name="vice_garage_"..slug
    local ok,key,reason=pcall(vise.gameui.picture_load,"vice_estates_photos/"..file..".png",name)
    if ok and type(key)=="string" then
        local expected=vise.mm3_64(name)
        local found,ready=pcall(native,"GRAPHICS::_IS_TEXTURE_IN_DICT","u64,u32->b",key,vise.joaat(name))
        if string.lower(key)==string.lower(expected) and found and ready==true then
            photos[id]=true
            photoCount+=1
            timer=0
        else
            log("Unverified photo "..file.." key="..key..", using parking icon")
        end
    else
        if not retried then
            retried=true
            retryAt=1
            return
        end
        log("Photo unavailable "..file.." ("..tostring(reason or key)..")")
    end
    retried=false
    nextPhoto+=1
    if nextPhoto>#photoQueue then log(string.format("Garage photos ready %d/%d",photoCount,#photoQueue)) end
end
local function read(name,sig,...)
    local ok,res=pcall(native,name,sig,...)
    if ok then return tonumber(res) end
    return nil
end
local function inventory()
    local ped=native("PLAYER::PLAYER_PED_ID","->h")
    if not ped or ped==0 then return nil end
    local id=read("INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED","h->i32",ped)
    -- Inventory IDs are signed in VISE, e.g. 0xC0000002.
    if id and id~=0 and id~=-1 then return id end
    return nil
end
local function candidates()
    local inv=inventory()
    if not inv then return "off","Inventory unavailable" end
    local keys,names,owned={},{},0
    for _,row in ipairs(garages) do
        local id=row[1]
        local qty=read("INVENTORY::_INVENTORY_GET_ITEM_QUANTITY_WITH_ITEMID","i32,u32,b->i64",inv,id,false)
        if qty and qty>0 then
            owned+=1
            -- Keep the card after purchase. A prefixed key never unlocks a sale.
            if row[3] then table.insert(keys,string.format("~%08X",id)) end
        elseif qty==0 then
            local costs=read("ITEMDATABASE::_ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT","u32,i32->i32",id,0)
            if costs and costs>0 then
                table.insert(keys,string.format("%08X",id))
                table.insert(names,row[2])
            end
        end
    end
    -- Photo tokens alone cannot enable a sale or a property query.
    if #keys>0 then
        for _,id in ipairs(photoQueue) do
            if photos[id] then table.insert(keys,string.format("@%08X",id)) end
        end
    end
    local value=if #keys==0 then "off" else "g1|"..table.concat(keys,"|")
    return value,string.format("Owned %d/%d, candidates %d [%s]",owned,#garages,#names,table.concat(names,", "))
end
local focused,entered=false,false
local fill,clear,previous=nil,nil,nil
local function reset()
    if previous and previous~="off" then pcall(vise.storage.set,"catalog","off") end
    if entered then log("Left app") end
    focused,entered,previous,timer=false,false,nil,0
end
local function update(dt)
    local s=phone.screen_state()
    if not s or not s.home_active or s.home_fill_active or s.native_overlay_busy
        or (s.overlay_token or 0)~=0 then reset() return end
    if s.home_fill_generation~=fill or s.home_clear_generation~=clear then
        reset()
        fill,clear=s.home_fill_generation,s.home_clear_generation
    end
    if s.focused_app_kind=="stock_app" and s.focused_app_id==APP then
        local tile=phone.selected_app()
        if not tile or tile.custom or tile.locked or tile.id~=APP or tile.tile_id~=APP or tile.label_hash~=LABEL then
            reset() return
        end
        if entered then reset() end
        focused=true
    elseif focused and s.focused_app_kind=="none" and (s.focused_app_id or 0)==0 then
        if not entered then
            entered=true
            timer=0
            log("Original app opened")
        end
    else
        reset() return
    end
    timer-=dt
    if timer>0 then return end
    timer=1
    local ok,busy=pcall(function() return vise.story.is_mission_active() end)
    if not ok or type(busy)~="boolean" then ok,busy=pcall(vise.gameui.mission_flag) end
    if not ok or busy~=false then reset() return end
    local value,status=candidates()
    if not vise.storage.set("catalog",value) then
        reset()
        log("Could not update garage list")
        return
    end
    if previous~=value then log(status) end
    previous=value
end
local failed=false
vise.on_tick(function(dt)
    if failed then return end
    if nextPhoto<=#photoQueue then
        local ok,err=pcall(loadPhoto,dt)
        if not ok then
            nextPhoto=#photoQueue+1
            log("Photo preload stopped: "..tostring(err))
        end
    end
    local ok,err=pcall(update,dt)
    if not ok then
        failed=true
        reset()
        log("Native garage extension stopped: "..tostring(err))
    end
end)
vise.on_unload(reset)
log("Native garage extension ready. Open Vice City Real Estate.")
