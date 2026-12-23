import pluginVue from 'eslint-plugin-vue'
import { defineConfigWithVueTs, vueTsConfigs } from '@vue/eslint-config-typescript'
import skipFormatting from '@vue/eslint-config-prettier/skip-formatting'

export default defineConfigWithVueTs(
  { name: 'app/files', files: ['ui/**/*.{ts,mts,vue}'] },
  {
    name: 'app/ignores',
    ignores: [
      '**/dist/**',
      'target/**',
      'src-tauri/**',
      'ui/src/bindings.ts',
      'test-results/**',
      'playwright-report/**',
    ],
  },
  pluginVue.configs['flat/recommended'],
  vueTsConfigs.recommended,
  {
    name: 'app/rules',
    rules: {
      // Project rule: Options API only (see CLAUDE.md). Do not disable.
      'vue/component-api-style': ['error', ['options']],
    },
  },
  skipFormatting,
)
