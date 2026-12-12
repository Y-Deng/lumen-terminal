import conpty from './conpty.lock.json' with {type:'json'};
import {yaziVersion,yaziArchive,yaziAssets} from './yazi-runtime.mjs';

export const neovimVersion='0.12.6';
export const windowsRuntimeInputs=[
  {file:'nvim-win64.zip',url:'https://github.com/neovim/neovim/releases/download/v'+neovimVersion+'/nvim-win64.zip',
    sha256:'4e12b7103b601ffc8f25954b4da100f339faa73dccb69a5b135e897fa3d893ed'},
  {file:'conpty-'+conpty.version+'.zip',url:conpty.url,sha256:conpty.sha256},
  {file:'yazi-'+yaziVersion+'-windows-x64.zip',...yaziArchive},
  ...yaziAssets.map(([path,url,sha256])=>({file:'yazi-assets/'+path,url,sha256})),
];
export const windowsRuntimeVersions={neovim:neovimVersion,conpty:conpty.version,yazi:yaziVersion};
export const windowsRuntimeDirectories=['conpty','nvim','yazi','mime-ext.yazi'];
