-- Compatibility entry point for v1 clients and portable installations.
return dofile(vim.fs.joinpath(vim.fs.dirname(debug.getinfo(1,'S').source:sub(2)), 'editor.lua'))
