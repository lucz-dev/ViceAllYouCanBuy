-- Vice All you Can Buy / Fly & Float and Palma Realty. Game UI is English like the dealership.
local Input=require("ui_kit_input")
local Game=require("ui_kit_game")
local phone=vise.gameui.phone
local wake={key="vice_wake",name="FLY & FLOAT",iconPath="tile-wake.png",tabs={"Boat","Plane"}}
local keys={key="vice_keys",name="PALMA REALTY",iconPath="tile-keys.png",tabs={"Home","Hangar","Business"}}
local pageToken,visible,lastPage,nextPage=0,false,nil,0
local photoIndex=1
local apps={wake,keys}
local app,slot,rows,tab,index,view,choice,wait,note,age,refresh
local catalog,hangar={},false
local clock,retry=0,0
Game.install({hooks={},busy=function() return app~=nil end})

local function icon(a)
    return vise.gameui.picture_load("vice_market_assets/"..a.iconPath,a.key.."_icon")
end
local function money(v)
    local s=tostring(v)
    while true do
        local t,n=string.gsub(s,"^(%d+)(%d%d%d)","%1,%2")
        if n==0 then return "$"..s end
        s=t
    end
end
local function send(s)
    vise.events.emit("vice:request",s)
end
local function close()
    if app then
        send("page|off")
        phone.overlay_set(app.id,false)
        vise.log("[Vice market] Closed "..app.name)
    end
    lastPage,visible=nil,false
    app=nil
end
if vise.on_unload then vise.on_unload(close) end
local function filter()
    rows={}
    for _,v in ipairs(catalog) do if v.kind==app.tabs[tab] then table.insert(rows,v) end end
    index=math.clamp(index,1,math.max(#rows,1))
end
local function open(a)
    if not phone.overlay_set(a.id,true,a.name) then return end
    vise.log("[Vice market] Open "..a.name)
    app,slot,rows,tab,index,view,choice,wait,note,age,refresh=a,nil,{},1,1,"list",1,false,"",clock,clock+3
    send("list")
end
vise.events.on("vice:reply",function(data)
    if not app or type(data)~="string" then return end
    local f=string.split(data,"|")
    if f[1]=="screenFailed" then
        vise.log("[Vice market] Phone texture unavailable. Closing safely.")
        close()
    elseif f[1]=="screenReady" then
        if tonumber(f[2])==pageToken then visible=true end
    elseif f[1]=="market" then
        if slot and f[2]~=slot then view,wait,note="list",false,"Save changed" end
        slot,catalog,hangar=f[2],{},false
        for i=3,#f do
            local c=string.split(f[i],",")
            local v={id=c[1],kind=c[2],name=c[3],price=tonumber(c[4]),owned=c[5]=="1",rate=tonumber(c[6]),due=tonumber(c[7]),x=tonumber(c[8]),y=tonumber(c[9]),z=tonumber(c[10])}
            if v.id=="northern" then hangar=v.owned end
            table.insert(catalog,v)
        end
        filter()
    elseif f[1]=="result" then
        note=f[2]
        vise.log("[Vice market] "..note)
        if wait then
            wait,view,rows=false,"list",{}
            send("list")
        end
    end
end)
local function description(v)
    if v.kind=="Boat" then return if v.owned then "Pickup at Dalton Island marina" else "Dalton Island marina" end
    if v.kind=="Plane" then return if v.owned then "Pickup at Northern Airfield" elseif hangar then "Northern Airfield" else "Get the hangar in Palma Realty first" end
    if v.kind=="Hangar" then return "Unlocks planes in Fly & Float" end
    if v.kind=="Home" then return if v.owned then "Use Palma Realty at the front door" else "Private residence" end
    return if v.owned then money(v.due).." available" else money(v.rate).." per game day"
end
local function action(v)
    if not v.owned then
        if v.kind=="Plane" and not hangar then return nil end
        return "buy","Buy for "..money(v.price)
    end
    if v.kind=="Business" and v.due>0 then return "collect","Collect "..money(v.due) end
    if v.kind=="Home" then return "use","Enter or leave" end
    if v.kind=="Boat" or v.kind=="Plane" then return "use","Pick up here" end
end
local function safe()
    local ok,b=pcall(function() return vise.story.is_mission_active() end)
    if ok and type(b)=="boolean" then return not b end
    return vise.gameui.mission_flag and vise.gameui.mission_flag()==false
end
local function render()
    local v=rows[index]
    if not v then return end
    local mask=""
    for _,row in ipairs(rows) do mask..=if row.owned then "1" else "0" end
    local _,label=action(v)
    local page=table.concat({v.id,view,tostring(choice),if view=="detail" and v.kind=="Home" then tostring(photoIndex) else "1",mask,string.sub(note,1,37),description(v),label or ""},"|")
    if page~=lastPage then
        pageToken+=1
        lastPage,visible=page,false
        nextPage=0
    end
    if clock>=nextPage then
        nextPage=clock+0.45
        send("page|"..pageToken.."|"..page)
    end
end
local function controls()
    Game.next_tick()
    local function key(k,p) return Input.combo("market_"..k,k,{p}) end
    local back,ok=key("BACK","B"),key("RETURN","A")
    local up,down=key("W","DPAD_UP"),key("S","DPAD_DOWN")
    local l,r=key("Q","DPAD_LEFT"),key("E","DPAD_RIGHT")
    local left,right=key("LEFT",nil),key("RIGHT",nil)
    l,r=l or left,r or right
    Input.block_game()
    if clock-age<0.20 then return end
    if back then
        if view=="list" or wait then close() else view,note="list","" end
        return
    end
    local v=rows[index]
    if wait or not v then return end
    if ok and not visible then return end
    if view=="list" then
        if l~=r then
            tab=(tab-1+(if r then 1 else -1))%#app.tabs+1
            index,note=1,""
            filter()
        elseif up~=down then
            index=(index-1+(if down then 1 else -1))%#rows+1
            note=""
        elseif ok then view,choice,note,photoIndex="detail",1,"",1 end
        return
    end
    local op=action(v)
    if v.kind=="Home" and l~=r then
        -- Browsing photos cannot move the action or approve a purchase.
        if view=="detail" then photoIndex=(photoIndex-1+(if r then 1 else -1))%2+1 end
        return
    end
    if up~=down or l~=r then
        if op then choice=3-choice end
    elseif ok then
        if choice==1 then
            if view=="confirm" then view,choice="detail",1 return end
            local success=pcall(vise.native.call,"HUD::_SET_NEW_WAYPOINT_AT_COORD","f32,f32,f32,i32->",v.x,v.y,v.z,0)
            view,note="list",if success then "GPS route set" else "GPS unavailable"
        elseif op then
            if view~="confirm" and op=="buy" then view,choice="confirm",1 return end
            if not safe() then note="Available outside missions" return end
            wait,age,note=true,clock,"Working..."
            send(op.."|"..slot.."|"..v.id)
        end
    end
end
vise.log("[Vice market] Fly & Float and Palma Realty ready")
vise.on_tick(function(dt)
    clock+=dt
    if not vise.native.available() then close() return end
    if clock>=retry and (not wake.id or not keys.id) then
        retry=clock+2
        for _,a in ipairs(apps) do
            if not a.id then
                a.icon=a.icon or icon(a)
                if a.icon then
                    a.id=phone.app_add(a.key,a.name,a.icon)
                    if a.id then vise.log("[Vice market] Registered "..a.name) end
                end
            end
        end
    end
    if not app then
        for _,a in ipairs(apps) do
            if a.id then
                local id,err=phone.app_poll(a.id)
                if id==a.id then open(a) break elseif err=="not_found" then a.id=nil end
            end
        end
    end
    if not app then return end
    local s=phone.screen_state()
    if not s or not s.home_active or s.overlay_token~=app.id then close() return end
    if wait and clock-age>16 then
        wait,view,note,rows=false,"list","Check status before retry",{}
        refresh=0
    end
    if not wait and clock>=refresh then
        refresh=clock+3
        send("list")
    end
    render()
    controls()
    if app then render() end
end)
