import {describe,expect,it} from 'vitest';
import {defaults,effectiveTheme,parsePreferences} from './preferences';
import {en,ru} from '../locales';
describe('preferences',()=>{it('uses system language and theme',()=>{expect(defaults('ru-RU')).toEqual({language:'ru',theme:'system'});expect(defaults('de-DE').language).toBe('en');expect(effectiveTheme('system',true)).toBe('dark');expect(effectiveTheme('light',true)).toBe('light');});it('recovers corrupt preferences',()=>{expect(parsePreferences('{','ru').language).toBe('ru');expect(parsePreferences('{"language":"fr","theme":"blue"}','en')).toEqual(defaults('en'));});it('localization keys match',()=>expect(Object.keys(ru).sort()).toEqual(Object.keys(en).sort()));});
