import type { Language,Theme } from './contracts';
export type Preferences = {language:Language;theme:Theme};
export function defaults(locale:string):Preferences{return {language:locale.toLowerCase().startsWith('ru')?'ru':'en',theme:'system'};}
export function parsePreferences(raw:string|null,locale:string):Preferences{
  const base=defaults(locale);if(!raw)return base;
  try {const result=JSON.parse(raw) as Partial<Preferences>;return {language: result.language==='ru'||result.language==='en'?result.language:base.language,theme:result.theme==='dark'||result.theme==='light'||result.theme==='system'?result.theme:base.theme};}catch{return base;}
}
export function effectiveTheme(theme:Theme,dark:boolean):'light'|'dark'{return theme==='system'?(dark?'dark':'light'):theme;}
