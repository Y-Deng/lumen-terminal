// One classification is used by the installer, the CLI and the generated inventory.
export const aliases=['bin/lumen.exe','bin/lumen-rich.exe','bin/lumen-media.exe'];
export function owner(file) {
  if(!file.split('/').every(s=>s && s!=='.' && s!=='..' && !/[\\:"{}\r\n]/.test(s)))
    throw Error('Invalid component path '+file);
  const marker=/^components\/(nvim|yazi|lcode)\.installed$/.exec(file);
  if(marker) return marker[1];
  if (/^(?:plugins\/|nvim\/|nvim-sources\.pack$|integrations\/nvim\/|bin\/nvim\.exe$|third-party\/lazyvim-plugins\.json$)/.test(file))return 'nvim';
  const ext=/^extensions\/(yazi|lcode)\//.exec(file);
  if(ext)return ext[1];
  if(/^(?:integrations\/shell\/(?:init|yazi)\.ps1|bin\/(?:lumen-plugin|yazi|lcode)\.exe)$/.test(file))return 'core';
  if (/^(?:Lumen-Rune\.exe$|sample\.md$|components\.json$|manifest\.json$|conpty\/|examples\/|sdk\/|integrations\/display-metrics\.json$|bin\/lumen(?:-preview|-media|-rich)?\.exe$|third-party\/(?:rune|native|windows-runtime))/.test(file))return 'core';
  throw Error('Unassigned file '+file);
}

export function catalog(version,files) {
  const components=Object.fromEntries(Object.entries({
    core:'Lumen Rune',nvim:'Neovim + LazyVim',yazi:'Yazi',lcode:'Lcode'
  }).map(([id,label])=>[id,{label,required:id==='core'||id==='nvim',files:{}}]));
  for(const [file,size] of Object.entries(files))components[owner(file)].files[file]=size;
  for(const [id,part] of Object.entries(components)) {
    if(!Object.keys(part.files).length)throw Error('Empty component '+id);
  }
  return {version,components};
}
