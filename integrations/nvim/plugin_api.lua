-- v1 process plugin requests arrive in the existing private per-pane inbox.
-- Never parse a plugin operation from terminal output. These grants document
-- trusted local capabilities, not OS isolation from hostile same-user code.
return function(editor, project, read_json, publish, media, inbox, scope)
  local uv = vim.uv
  local api = vim.api
  local permissions = {
    selection = "editor.selection", context = "workspace.read", open = "editor.open", jump = "editor.open",
    register = "editor.write", scratch = "editor.write", subscribe = "events", unsubscribe = "events",
  }
  local function nonce(s)
    return type(s) == "string" and #s == 32 and s:match("^[a-f0-9]+$")
  end

  local function authorize(r)
    local permission = permissions[r.method]
    assert(permission and nonce(r.session), "Unknown method or session")
    assert(type(r.origin) == "string" and #r.origin <= 64 and r.origin:match("^lumen%-preview%-%w+$"), "Invalid source pane")
    local pane = vim.fs.joinpath(vim.fs.dirname(media), r.origin)
    local info = uv.fs_lstat(pane)
    assert(info and info.type == "directory", "Source pane closed")
    local grant = read_json(vim.fs.joinpath(pane, "plugin-" .. r.session .. ".json"), 8192)
    assert(grant and grant.v == 1 and grant.scope == scope and type(grant.id) == "string" and grant.id == r.plugin
      and type(grant.pid) == "number" and grant.pid > 0 and uv.kill(grant.pid, 0) ~= nil, "Inactive plugin")
    local project_root = project.root(vim.fn.getcwd())
    assert(project_root and r.project == project_root, "Editor project changed")
    if grant.origin and grant.origin ~= vim.NIL then
      assert(grant.origin == vim.fs.basename(media), "Plugin belongs to a different pane")
    else
      assert(project.root(grant.cwd) == project_root, "Plugin belongs to a different project")
    end
    assert(vim.islist(grant.permissions) and vim.list_contains(grant.permissions, permission), "Missing " .. permission)
    if permission == "events" then
      assert(vim.list_contains(grant.permissions, "workspace.read"), "Missing workspace.read")
    end
    return project_root
  end

  -- At most one overwritten mailbox per subscription. No idle timer, document
  -- watcher or event work at all until a client requests a short-lived lease.
  local subscribers = {}
  local events = { ["editor.opened"] = "BufEnter", ["editor.saved"] = "BufWritePost" }
  local closed, group = false, nil
  local function drop(id)
    uv.fs_unlink(subscribers[id].mailbox)
    subscribers[id] = nil
    if group and not next(subscribers) then
      api.nvim_del_augroup_by_id(group)
      group = nil
    end
  end
  local function expire(g)
    if closed or g ~= group then return end
    for id, sub in pairs(subscribers) do
      if uv.hrtime() > sub.until_ns or not pcall(authorize, sub.request) then drop(id) end
    end
    if g == group then vim.defer_fn(function() expire(g) end, 2000) end
  end
  local function notify(args)
    if vim.bo[args.buf].buftype ~= "" then return end
    local path = api.nvim_buf_get_name(args.buf)
    if path == "" then return end
    for _, sub in pairs(subscribers) do
      local req = sub.request
      if events[req.event] == args.event then
        sub.latest = path
        if not sub.pending then
          sub.pending = true
          vim.defer_fn(function()
            sub.pending = false
            if closed or subscribers[req.sub] ~= sub then return end
            if uv.hrtime() > sub.until_ns or not pcall(authorize, req) then drop(req.sub); return end
            local real = project.canonical(sub.latest)
            if not real or not project.contains(req.project, real) then return end
            sub.seq = sub.seq + 1
            publish(sub.mailbox, {event=req.event, file=real, seq=sub.seq})
          end, 50)
        end
      end
    end
  end
  local function subscription(r)
    assert(nonce(r.sub) and events[r.event], "Invalid subscription")
    local sub = subscribers[r.sub]
    if sub then
      assert(sub.request.session == r.session and sub.request.event == r.event, "Wrong subscription")
    end
    if r.method == "unsubscribe" then
      if sub then drop(r.sub) end
      return true
    end
    if not sub then
      assert(vim.tbl_count(subscribers) < 8, "Too many subscribers")
      sub = {request=r, seq=0, mailbox=vim.fs.joinpath(inbox, r.sub .. ".event.json")}
      subscribers[r.sub] = sub
    end
    sub.until_ns = uv.hrtime() + 60e9
    if not group then
      group = api.nvim_create_augroup("LumenEditorEvents", {})
      api.nvim_create_autocmd({"BufEnter", "BufWritePost"}, {group=group, callback=notify})
      expire(group)
    end
    return true
  end

  local function call(r)
    local root = authorize(r)
    if r.method == "subscribe" or r.method == "unsubscribe" then return subscription(r) end
    if r.method == "context" or r.method == "selection" then
      assert(vim.bo.buftype == "", "Select a regular file buffer")
      local name = api.nvim_buf_get_name(0)
      local real = project.canonical(name)
      if not real and name ~= "" and not uv.fs_lstat(name) then
        -- A named unsaved file is allowed if its existing parent is inside the project.
        real = project.canonical(vim.fs.dirname(name))
      end
      assert(real and project.contains(root, real), "Buffer outside project")
    end
    if r.method == "context" then
      local cursor = api.nvim_win_get_cursor(0)
      return {root=root, file=api.nvim_buf_get_name(0), line=cursor[1],
        column=vim.fn.strchars(api.nvim_get_current_line():sub(1,cursor[2]))+1, byteColumn=cursor[2]+1}
    end
    if r.method == "selection" then
      local mode = vim.fn.mode()
      assert(mode == "v" or mode == "V" or mode == "\22" or (mode == "n" and r.currentLine == true),
        "Select text in Neovim first")
      return editor.capture()
    end
    if r.method == "open" or r.method == "jump" then
      assert(type(r.file) == "string" and #r.file <= 4096 and not r.file:find("%c"), "Invalid path")
      local file = assert(project.resolve_file(root, r.file), "Path outside project")
      for _, n in pairs({line=r.line or 0, column=r.column or 0}) do
        assert(type(n) == "number" and n >= 1 and n <= 2147483647 and n % 1 == 0, "Invalid position")
      end
      editor.open_location(file, r.line, r.column)
      if r.method == "jump" then return r.id end
      return true
    end
    assert(type(r.text) == "string" and #r.text <= 65536 and not r.text:find("%z"), "Invalid result")
    local lines = vim.split(r.text:gsub("\r\n","\n"), "\n", {plain=true})
    if r.method == "register" then
      assert(vim.fn.setreg("l", lines, "v") == 0, "Cannot set register")
    elseif r.method == "scratch" then
      assert(vim.fn.mode() == "n", "Enter normal mode first")
      editor.scratch(lines, "text")
    else error("Unsupported operation") end
    return true
  end
  return {call=call, close=function()
    closed = true
    for id in pairs(subscribers) do drop(id) end
  end}
end
