# Internationalization (i18n) of the web interface

This document explains how to use and extend the translation system for the web interface.

## Overview

The web interface uses **ngx-translate**: each language is a JSON file in
`src/assets/i18n/`, loaded at runtime when the language is selected.

### Supported Languages

- 🇺🇸 **English (en)** - Default language
- 🇫🇷 **French (fr)**
- 🇪🇸 **Spanish (es)**
- 🇩🇪 **German (de)**
- 🇮🇹 **Italian (it)**
- 🇷🇴 **Romanian (ro)**
- 🇵🇱 **Polish (pl)**
- 🇧🇬 **Bulgarian (bg)**
- 🇩🇰 **Danish (da)**
- 🇨🇳 **Chinese, Simplified (zh-CN)**

## File Structure

```
src/assets/i18n/
├── en.json    # English (reference)
├── fr.json    # French
├── es.json    # Spanish
├── de.json    # German
├── it.json    # Italian
├── ro.json    # Romanian
├── pl.json    # Polish
├── bg.json    # Bulgarian
├── da.json    # Danish
└── zh-CN.json # Chinese (Simplified)
```

## Translation Key Structure

Translations are organized in logical categories:

```json
{
  "COMMON": {
    "LOADING": "Loading...",
    "SAVE": "Save",
    "CANCEL": "Cancel"
  },
  "NAVIGATION": {
    "HOME": "Home",
    "SETTINGS": "Settings"
  },
  "HOME": {
    "HASH_RATE": "Hash Rate",
    "SHARES": "Shares"
  },
  "SETTINGS": {
    "TITLE": "Settings",
    "POOL_SETTINGS": "Pool Settings"
  },
  "UNITS": {
    "HASHRATE": "Gh/s",
    "TEMPERATURE": "°C"
  }
}
```

## Usage in Templates

### Simple Translation
```html
<h1>{{ 'HOME.HASH_RATE' | translate }}</h1>
```

### Translation with Interpolation
```html
<span [nbTooltip]="'HOME.HASH_RATE_TOOLTIP' | translate">
```

### Translation with Parameters
```html
<p>{{ 'WELCOME_MESSAGE' | translate: {name: userName} }}</p>
```

### Conditional Translation
```html
<span>{{
  isConnected ?
  ('HOME.CONNECTED' | translate) :
  ('HOME.DISCONNECTED' | translate)
}}</span>
```

## Usage in TypeScript Components

### Import the Service
```typescript
import { TranslateService } from '@ngx-translate/core';
```

### Inject in Constructor
```typescript
constructor(private translate: TranslateService) {}
```

### Synchronous Translation
```typescript
const message = this.translate.instant('COMMON.SAVE');
```

### Asynchronous Translation
```typescript
this.translate.get('COMMON.SAVE').subscribe(translation => {
  console.log(translation);
});
```

## Language Selector

The language selector is available on the Settings page and uses **NgRx Store** for state management.

### Component: `LanguageSelectorComponent`
- **Location**: `src/app/@i18n/container/language-selector/`
- **Features**:
  - Selection with flags
  - Persistence in localStorage
  - Synchronization with NgRx Store

## Contributing a Translation

Corrections and new languages are welcome. Please:

- **Open a pull request** with the JSON file, not an attachment in an issue.
- **Translate the values only.** Keys, `{{placeholders}}` and HTML tags stay
  exactly as in `en.json`. Product names and terms that are usually not
  translated (Stratum, InfluxDB, Discord Webhook, …) may stay English.
- **Run the checks** before you open the pull request:
  ```bash
  npm run i18n:check   # every language has the keys of en.json
  npm run build        # the web UI still builds
  ```
  CI runs `i18n:check` too.
- **Say how it was made:** if an AI translated it, mention it, and whether a
  native speaker reviewed it.
- **A new label** in `en.json` needs the same key in every other language. If
  you cannot translate it, use the English text, so the check passes.

## Adding a New Language

The following is an example of adding the Portuguese (pt) language.

### 1. Update the Model
In `src/app/@i18n/models/language.model.ts`:
```typescript
export type Language = 'fr' | 'en' | 'de' | 'es' | 'it' | 'ro' | 'pl' | 'bg' | 'da' | 'zh-CN' | 'pt';
```

### 2. Create Translation File
Create `src/assets/i18n/pt.json` with all translated keys.

### 3. Update the Application
In `src/app/app.component.ts`:
```typescript
translate.addLangs(['en', 'fr', 'es', 'de', 'it', 'ro', 'pl', 'bg', 'da', 'zh-CN', 'pt']);
```
Update the same list in `src/app/app.component.spec.ts`.

### 4. Add Option to Selector
In `language-selector.component.html`:
```html
<nb-option value="pt">
  <span class="flag-icon flag-icon-pt"></span>
  Português
</nb-option>
```

The release build renames every file in `src/assets/i18n/` to include the
commit hash (`.github/workflows/build.yml`, step "Insert Version"), so a new
language needs no change there.

## Adding a New Translation

### 1. Identify the Key
Use a clear convention: `SECTION.ELEMENT` (e.g., `HOME.HASH_RATE`)

### 2. Add to All JSON Files
The English text in `en.json`, the translations (or the English text) in all
other files:
```json
{
  "HOME": {
    "NEW_FEATURE": "New Feature"
  }
}
```

### 3. Use in Template
```html
<span>{{ 'HOME.NEW_FEATURE' | translate }}</span>
```

## Naming Conventions

- **UPPER_CASE** for keys
- **Dots** for hierarchy: `SECTION.SUBSECTION.ELEMENT`
- **Underscore** to separate words: `HASH_RATE`

### Recommended Categories:
- `COMMON`: Common elements (buttons, actions)
- `NAVIGATION`: Menus and navigation
- `HOME`: Home page
- `SETTINGS`: Settings page
- `SYSTEM`: System information
- `ERRORS`: Error messages
- `SUCCESS`: Success messages
- `UNITS`: Measurement units

## Testing and Validation

### Check for Missing Translations
```bash
npm run i18n:check
```
Lists the keys that are missing in a language or that `en.json` does not
have, and fails if there are any.

### Test Language Switching
1. Start the application: `npm start`
2. Use the language selector on the Settings page
3. Verify that all texts change

## Troubleshooting

### Translation Not Displayed
1. Check that the key exists in all JSON files
2. Check JSON syntax (commas, quotes)
3. Verify that ngx-translate is configured in the module

### Build Error
- Check that all JSON files are valid
- Ensure imports are correct

## Resources

- [ngx-translate Documentation](https://github.com/ngx-translate/core)
- [Language Codes ISO 639-1](https://en.wikipedia.org/wiki/List_of_ISO_639-1_codes)
