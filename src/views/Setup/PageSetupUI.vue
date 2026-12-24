<script setup lang="ts">
import { useRouter } from 'vue-router'
import { showUnavailable } from '@/util/showUnavailable'
import { pclText } from '@/api/pclLocale'
import { appearance } from '@/api/appearance'
import { homepagePresets, homepageRevision } from '@/api/customHomepage'
import { isTauri, invoke } from '@tauri-apps/api/core'
import { computed, ref, toRef } from 'vue'
import PButton from '@/components/widget/PButton.vue'
import PCard from '@/components/widget/PCard.vue'
import PCheckBox from '@/components/widget/PCheckBox.vue'
import PComboBox from '@/components/widget/PComboBox.vue'
import PHint from '@/components/widget/PHint.vue'
import PTextBox from '@/components/widget/PTextBox.vue'
import { openExternal } from '@/util/externalLink'
import { open } from '@tauri-apps/plugin-dialog'
import sideTip from '@/composables/sideTip'
withDefaults(defineProps<{ hasBackground?: boolean; hasMusic?: boolean }>(), {
  hasBackground: false,
  hasMusic: false,
})
const values = toRef(appearance, 'values')
function editHomepage() {
  void router.push('/homepageeditor')
}
const homepageOptions = [
  { key: '0', title: 'Setup.Ui.Homepage.Blank' },
  { key: '3', title: 'Setup.Ui.Homepage.Preset' },
  { key: '1', title: 'Setup.Ui.Homepage.LocalFile' },
  { key: '2', title: 'Setup.Ui.Homepage.NetUpdate' },
]
const homepagePresetOptions = computed(() =>
  homepagePresets.map((preset) => ({
    key: preset.key,
    text: pclText(
      preset.key === 'proto' ? 'Proto.About.Welcome' : `Setup.Ui.Homepage.Preset.${preset.name}`,
    ),
  })),
)
function setHomepageType(value: string) {
  values.value.UiCustomType = value
}
function refreshHomepage() {
  homepageRevision.value++
  sideTip.show(pclText('Setup.Ui.Homepage.Refresh.Success'), 'success')
}
const homepageWarningDismissed = ref(false)
try {
  homepageWarningDismissed.value = localStorage.getItem('pcl-homepage:warning-dismissed') === 'true'
} catch {
  /* Keep the warning visible when storage is unavailable. */
}
function dismissHomepageWarning() {
  homepageWarningDismissed.value = true
  try {
    localStorage.setItem('pcl-homepage:warning-dismissed', 'true')
  } catch {
    /* The dismissal remains active for this session. */
  }
}
const fonts = ref<string[]>([])
const fontOptions = computed(() => [
  { key: '', text: pclText('Common.Option.Default') },
  ...Array.from(
    new Set(
      [...fonts.value, values.value.ComboUiFont, values.value.ComboUiMotdFont].filter(
        (font) => font && font !== 'system-ui',
      ),
    ),
  )
    .sort()
    .map((font) => ({ key: font, text: font })),
])
if (isTauri())
  void invoke<string[]>('system_fonts')
    .then((result) => {
      fonts.value = result
    })
    .catch(console.error)

const router = useRouter()
async function changeTitleLogo() {
  if (!isTauri()) return
  const path = await open({
    multiple: false,
    filters: [{ name: 'Image', extensions: ['png', 'jpg', 'jpeg', 'gif', 'webp'] }],
  })
  if (typeof path !== 'string') return
  try {
    const dataUrl = await invoke<string>('set_title_logo', { path })
    values.value.UiLogoType = '3'
    window.dispatchEvent(new CustomEvent('title-logo-updated', { detail: dataUrl }))
  } catch (error) {
    console.error(error)
    sideTip.show(pclText('Setup.Ui.Error.OperationFailed'), 'warn')
  }
}
async function clearTitleLogo() {
  try {
    await invoke('clear_title_logo')
    values.value.UiLogoType = '1'
    window.dispatchEvent(new CustomEvent('title-logo-updated', { detail: null }))
  } catch (error) {
    console.error(error)
    sideTip.show(pclText('Setup.Ui.Error.OperationFailed'), 'warn')
  }
}
const featureHideGroups = [
  {
    label: 'Setup.Ui.FeatureHide.MainPage',
    items: [
      { key: 'CheckHiddenPageDownload', label: 'Setup.Ui.FeatureHide.Item.Download' },
      { key: 'CheckHiddenPageSetup', label: 'Setup.Ui.FeatureHide.Item.Settings' },
      { key: 'CheckHiddenPageTools', label: 'Setup.Ui.FeatureHide.Item.Tools' },
    ],
  },
  {
    label: 'Setup.Ui.FeatureHide.SubSetup',
    items: [
      { key: 'CheckHiddenSetupLaunch', label: 'Setup.Ui.FeatureHide.Item.Launch' },
      { key: 'CheckHiddenSetupJava', label: 'Java' },
      { key: 'CheckHiddenSetupGameManage', label: 'Setup.Ui.FeatureHide.Item.GameManage' },
      { key: 'CheckHiddenSetupGameLink', label: 'Setup.Ui.FeatureHide.Item.GameLink' },
      { key: 'CheckHiddenSetupUI', label: 'Setup.Ui.FeatureHide.Item.Ui' },
      { key: 'CheckHiddenSetupLauncherLanguage', label: 'Setup.Ui.FeatureHide.Item.Language' },
      { key: 'CheckHiddenLauncherMisc', label: 'Setup.Ui.FeatureHide.Item.Misc' },
      { key: 'CheckHiddenSetupUpdate', label: 'Setup.Ui.FeatureHide.Item.Update' },
      { key: 'CheckHiddenSetupAbout', label: 'Setup.Ui.FeatureHide.Item.About' },
      { key: 'CheckHiddenSetupFeedback', label: 'Setup.Ui.FeatureHide.Item.Feedback' },
      { key: 'CheckHiddenSetupLog', label: 'Setup.Ui.FeatureHide.Item.Log' },
    ],
  },
  {
    label: 'Setup.Ui.FeatureHide.SubTools',
    items: [
      { key: 'CheckHiddenToolsGameLink', label: 'Setup.Ui.FeatureHide.Item.Lobby' },
      { key: 'CheckHiddenToolsTest', label: 'Setup.Ui.FeatureHide.Item.Toolbox' },
    ],
  },
  {
    label: 'Setup.Ui.FeatureHide.SubInstance',
    items: [
      { key: 'CheckHiddenVersionEdit', label: 'Setup.Ui.FeatureHide.Item.Edit' },
      { key: 'CheckHiddenVersionExport', label: 'Setup.Ui.FeatureHide.Item.Export' },
      { key: 'CheckHiddenVersionSave', label: 'Setup.Ui.FeatureHide.Item.Save' },
      { key: 'CheckHiddenVersionScreenshot', label: 'Setup.Ui.FeatureHide.Item.Screenshot' },
      { key: 'CheckHiddenVersionMod', label: 'Mod' },
      { key: 'CheckHiddenVersionResourcePack', label: 'Setup.Ui.FeatureHide.Item.ResourcePack' },
      { key: 'CheckHiddenVersionShader', label: 'Setup.Ui.FeatureHide.Item.Shader' },
      { key: 'CheckHiddenVersionSchematic', label: 'Setup.Ui.FeatureHide.Item.Schematic' },
      { key: 'CheckHiddenVersionServer', label: 'Setup.Ui.FeatureHide.Item.Server' },
    ],
  },
  {
    label: 'Setup.Ui.FeatureHide.SpecificFeature',
    items: [
      {
        key: 'CheckHiddenFunctionSelect',
        label: 'Setup.Ui.FeatureHide.Item.InstanceSelect',
        tooltip: 'Setup.Ui.FeatureHide.Item.InstanceSelect.ToolTip',
      },
      {
        key: 'CheckHiddenFunctionModUpdate',
        label: 'Setup.Ui.FeatureHide.Item.ModUpdate',
        tooltip: 'Setup.Ui.FeatureHide.Item.ModUpdate.ToolTip',
      },
      {
        key: 'CheckHiddenFunctionHidden',
        label: 'Setup.Ui.FeatureHide.Item.FeatureHide',
        tooltip: 'Setup.Ui.FeatureHide.Item.FeatureHide.ToolTip',
      },
    ],
  },
] as const
</script>
<template>
  <div class="pcl-page">
    <PCard :title="pclText('Setup.Ui.Basic.Title')">
      <div class="pcl-card-body" style="display: grid">
        <div
          style="
            grid-row: 1 / span 1;
            grid-column: 1 / span 1;
            display: flex;
            flex-direction: column;
          "
        >
          <div
            style="
              height: 28px;
              margin: 0px 0px 7px 0px;
              display: grid;
              grid-template-columns:
                auto minmax(0, 1fr) 92px minmax(0, 1fr) 92px
                minmax(0, 1fr);
            "
          >
            <span
              style="
                grid-row: 1 / span 1;
                grid-column: 1 / span 1;
                margin-right: 20px;
                justify-self: start;
                align-self: center;
              "
              class="pcl-text"
              >{{ pclText('Setup.Ui.Theme.Title') }}</span
            >
            <PComboBox
              style="grid-row: 1 / span 1; grid-column: 2 / span 1"
              :options="[
                { key: '0', text: pclText('Setup.Ui.Theme.Light') },
                { key: '1', text: pclText('Setup.Ui.Theme.Dark') },
                { key: '2', text: pclText('Setup.Ui.Theme.FollowSystem') },
              ]"
              v-model="values.ComboDarkMode"
            />
            <span
              style="
                grid-row: 1 / span 1;
                grid-column: 3 / span 1;
                justify-self: center;
                align-self: center;
              "
              class="pcl-text"
              >{{ pclText('Setup.Ui.Theme.LightColor') }}</span
            >
            <PComboBox
              style="grid-row: 1 / span 1; grid-column: 4 / span 1"
              :options="
                ['SkyBlue', 'CatBlue', 'CrashBlue'].map((color, index) => ({
                  key: String(index),
                  text: pclText(`Setup.Ui.Theme.Color.${color}`),
                }))
              "
              v-model="values.ComboLightColor"
            />
            <span
              style="
                grid-row: 1 / span 1;
                grid-column: 5 / span 1;
                justify-self: center;
                align-self: center;
              "
              class="pcl-text"
              >{{ pclText('Setup.Ui.Theme.DarkColor') }}</span
            >
            <PComboBox
              style="grid-row: 1 / span 1; grid-column: 6 / span 1"
              :options="
                ['SkyBlue', 'CatBlue', 'CrashBlue'].map((color, index) => ({
                  key: String(index),
                  text: pclText(`Setup.Ui.Theme.Color.${color}`),
                }))
              "
              v-model="values.ComboDarkColor"
            />
          </div>
          <PCheckBox
            :disabled="!isTauri()"
            id="PageSetupUI-CheckLockWindowSize"
            :label="pclText('Setup.Ui.Basic.LockWindow')"
            v-model="values.CheckLockWindowSize"
          />
          <PCheckBox
            id="PageSetupUI-CheckShowLaunchingHint"
            :label="pclText('Setup.Ui.Basic.ShowTriviaHint')"
            v-model="values.CheckShowLaunchingHint"
          />
        </div>
      </div>
    </PCard>
    <PCard :title="pclText('Setup.Ui.Font.Title')">
      <div
        class="pcl-card-body"
        style="
          display: grid;
          grid-template-columns: auto 25px minmax(0, 1fr);
          grid-template-rows: 30px 10px minmax(0, 1fr);
        "
      >
        <span
          style="grid-row: 1 / span 1; grid-column: 1 / span 1; align-self: center"
          class="pcl-text"
          >{{ pclText('Setup.Ui.Font.Global') }}</span
        >
        <PComboBox
          style="grid-row: 1 / span 1; grid-column: 3 / span 1"
          :options="fontOptions"
          :title="pclText('Setup.Ui.Font.Global.ToolTip')"
          v-model="values.ComboUiFont"
        />
        <span
          style="grid-row: 3 / span 1; grid-column: 1 / span 1; align-self: center"
          class="pcl-text"
          >{{ pclText('Setup.Ui.Font.Motd') }}</span
        >
        <PComboBox
          style="grid-row: 3 / span 1; grid-column: 3 / span 1"
          :options="fontOptions"
          :title="pclText('Setup.Ui.Font.Motd.ToolTip')"
          v-model="values.ComboUiMotdFont"
        />
      </div>
    </PCard>
    <PCard :title="pclText('Setup.Ui.Background.TitleDefault')">
      <div class="pcl-card-body">
        <template v-if="hasBackground">
          <div class="pcl-form-row">
            <label>{{ pclText('Setup.Ui.Background.ContentAdapt') }}</label
            ><PComboBox
              disabled
              :options="
                [
                  'Smart',
                  'Center',
                  'Fit',
                  'Stretch',
                  'Tile',
                  'TopLeft',
                  'TopRight',
                  'BottomLeft',
                  'BottomRight',
                ].map((key, index) => ({
                  key: String(index),
                  text: pclText(`Setup.Ui.Background.Suit.${key}`),
                }))
              "
              :model-value="String(values.ComboBackgroundSuit)"
              @update:model-value="(value) => (values.ComboBackgroundSuit = value || '0')"
            />
          </div>
          <div class="pcl-form-row">
            <label for="background-opacity">{{ pclText('Setup.Ui.Basic.Opacity2') }}</label
            ><input
              disabled
              id="background-opacity"
              type="range"
              min="0"
              max="1000"
              v-model.number="values.SliderBackgroundOpacity"
            />
          </div>
          <div class="pcl-form-row">
            <label for="background-blur">{{ pclText('Setup.Ui.Background.Blur') }}</label
            ><input
              disabled
              id="background-blur"
              type="range"
              min="0"
              max="40"
              v-model.number="values.SliderBackgroundBlur"
            />
          </div>
        </template>
        <PCheckBox
          disabled
          :title="pclText('Setup.Ui.Background.PauseVideo.ToolTip')"
          id="PageSetupUI-CheckAutoPauseVideo"
          :label="pclText('Setup.Ui.Background.PauseVideo')"
          v-model="values.CheckAutoPauseVideo"
        />
        <PCheckBox
          id="PageSetupUI-CheckBackgroundColorful"
          :label="pclText('Setup.Ui.Background.ColorOverlay')"
          v-model="values.CheckBackgroundColorful"
        />
        <div class="pcl-button-row pcl-button-row-fill">
          <PButton
            style="min-width: 140px; padding: 0px 13px"
            :title="pclText('Setup.Ui.Background.OpenFolder.ToolTip')"
            @click="showUnavailable"
            >{{ pclText('Common.Action.OpenFolder') }}</PButton
          >
          <PButton
            style="min-width: 140px; padding: 0px 13px"
            :title="pclText('Setup.Ui.Background.Refresh.ToolTip')"
            @click="showUnavailable"
            >{{ pclText('Setup.Ui.Background.Refresh') }}</PButton
          ><PButton v-if="hasBackground" type="warn" @click="showUnavailable">{{
            pclText('Setup.Ui.Background.Clear')
          }}</PButton>
        </div>
      </div>
    </PCard>
    <PCard :title="pclText('Setup.Ui.Music.Title')">
      <div class="pcl-card-body">
        <template v-if="hasMusic">
          <div class="pcl-form-row">
            <label for="music-volume">{{ pclText('Setup.Ui.Music.Volume') }}</label
            ><input
              disabled
              id="music-volume"
              type="range"
              min="0"
              max="1000"
              v-model.number="values.SliderMusicVolume"
            />
          </div>
          <div style="display: flex; flex-direction: column; margin-bottom: 8px">
            <PCheckBox
              disabled
              v-for="setting in [
                { id: 'CheckMusicRandom', key: 'Shuffle' },
                { id: 'CheckMusicAuto', key: 'AutoStart' },
                { id: 'CheckMusicStart', key: 'StartInGame' },
                { id: 'CheckMusicStop', key: 'StopInGame' },
                { id: 'CheckMusicSMTC', key: 'Smtc' },
              ]"
              :key="setting.id"
              :id="`PageSetupUI-${setting.id}`"
              :label="pclText(`Setup.Ui.Music.${setting.key}`)"
              :model-value="Boolean(values[setting.id])"
              @update:model-value="(value) => (values[setting.id] = value)"
            />
          </div>
        </template>
        <div class="pcl-button-row pcl-button-row-fill">
          <PButton
            style="min-width: 140px; padding: 0px 13px"
            :title="pclText('Setup.Ui.Music.OpenFolder.ToolTip')"
            @click="showUnavailable"
            >{{ pclText('Common.Action.OpenFolder') }}</PButton
          >
          <PButton
            style="min-width: 140px; padding: 0px 13px"
            :title="pclText('Setup.Ui.Music.Refresh.ToolTip')"
            @click="showUnavailable"
            >{{ pclText('Setup.Ui.Music.Refresh') }}</PButton
          ><PButton v-if="hasMusic" type="warn" @click="showUnavailable">{{
            pclText('Setup.Ui.Music.Clear')
          }}</PButton>
        </div>
      </div>
    </PCard>
    <PCard :title="pclText('Setup.Ui.Logo.Title')">
      <div class="pcl-card-body">
        <div class="setup-radio-options">
          <label class="pcl-radio"
            ><input
              type="radio"
              name="title-logo-type"
              :checked="values.UiLogoType === '0'"
              value="0"
              @change="values.UiLogoType = '0'"
            />{{ pclText('Setup.Ui.Logo.None') }}</label
          >
          <label class="pcl-radio"
            ><input
              type="radio"
              name="title-logo-type"
              :checked="values.UiLogoType === '1'"
              value="1"
              @change="values.UiLogoType = '1'"
            />{{ pclText('Common.Option.Default') }}</label
          >
          <label class="pcl-radio"
            ><input
              type="radio"
              name="title-logo-type"
              :checked="values.UiLogoType === '2'"
              value="2"
              @change="values.UiLogoType = '2'"
            />{{ pclText('Setup.Ui.Logo.Text') }}</label
          >
          <label class="pcl-radio"
            ><input
              type="radio"
              name="title-logo-type"
              :checked="values.UiLogoType === '3'"
              value="3"
              @change="values.UiLogoType = '3'"
            />{{ pclText('Setup.Ui.Logo.Image') }}</label
          >
        </div>
        <PCheckBox
          v-if="values.UiLogoType === '0'"
          style="margin: 8px 0 3px"
          id="PageSetupUI-CheckLogoLeft"
          :label="pclText('Setup.Ui.Logo.LeftAlign')"
          v-model="values.CheckLogoLeft"
        />
        <div
          style="
            margin: 14px 0px 5px 0px;
            display: grid;
            grid-template-columns: auto minmax(0, 1fr);
          "
          v-if="values.UiLogoType === '2'"
        >
          <span
            style="
              grid-row: 1 / span 1;
              grid-column: 1 / span 1;
              justify-self: start;
              align-self: center;
            "
            class="pcl-text pcl-grid-label"
            >{{ pclText('Setup.Ui.Logo.TextLabel') }}</span
          >
          <PTextBox
            style="grid-row: 1 / span 1; grid-column: 2 / span 1"
            :placeholder="pclText('Setup.Ui.Logo.TextLabel')"
            v-model="values.TextLogoText"
          />
        </div>
        <div
          class="pcl-button-row pcl-button-row-fill pcl-button-row-spaced logo-image-actions"
          v-if="values.UiLogoType === '3'"
        >
          <PButton style="min-width: 140px; padding: 0px 13px" @click="changeTitleLogo">{{
            pclText('Setup.Ui.Logo.ChangeImage')
          }}</PButton>
          <PButton
            style="min-width: 140px; padding: 0px 13px"
            @click="clearTitleLogo"
            type="warn"
            >{{ pclText('Setup.Ui.Logo.ClearImage') }}</PButton
          >
        </div>
      </div>
    </PCard>
    <PCard :title="pclText('Setup.Ui.Homepage.Title')">
      <div class="homepage-settings">
        <div class="setup-radio-options homepage-options">
          <label v-for="option in homepageOptions" :key="option.key" class="pcl-radio">
            <input
              type="radio"
              name="homepage-type"
              :checked="values.UiCustomType === option.key"
              :value="option.key"
              @change="setHomepageType(option.key)"
            />{{ pclText(option.title) }}
          </label>
        </div>
        <PHint v-if="values.UiCustomType === '1'" severity="info" class="homepage-hint">{{
          pclText('Proto.Homepage.LocalHint')
        }}</PHint>
        <PHint v-else-if="values.UiCustomType === '2'" severity="info" class="homepage-hint">
          {{ pclText('Setup.Ui.Homepage.NetUpdate.Hint') }}
          <button
            type="button"
            class="homepage-hint-link"
            @click="openExternal('https://github.com/PCL-Community/PCL-CE/discussions')"
          >
            {{ pclText('Proto.Homepage.Submit') }}
          </button>
        </PHint>
        <PHint
          v-if="
            (values.UiCustomType === '1' || values.UiCustomType === '2') &&
            !homepageWarningDismissed
          "
          severity="warning"
          closable
          @close="dismissHomepageWarning"
          >{{ pclText('Setup.Ui.Homepage.NetWarning') }}</PHint
        >
        <div v-if="values.UiCustomType === '2'" class="pcl-form-row">
          <label for="homepage-url">{{ pclText('Setup.Ui.Homepage.DownloadUrl') }}</label>
          <PTextBox
            input-id="homepage-url"
            v-model="values.TextCustomNet"
            placeholder="https://example.com/Custom.xaml"
          />
        </div>
        <div v-if="values.UiCustomType === '3'" class="pcl-form-row">
          <label>{{ pclText('Setup.Ui.Homepage.PresetLabel') }}</label>
          <PComboBox
            v-model="values.ComboCustomPreset"
            :options="homepagePresetOptions"
            :aria-label="pclText('Setup.Ui.Homepage.PresetLabel')"
          />
        </div>
        <div v-if="values.UiCustomType === '1'" class="homepage-actions">
          <PButton type="tint" @click="refreshHomepage">{{
            pclText('Setup.Ui.Homepage.Refresh')
          }}</PButton>
          <PButton @click="editHomepage">{{ pclText('Proto.Title.HomepageEditor') }}</PButton>
          <PButton @click="openExternal('https://docs.pclc.cc/ce/customization/xaml-format')">{{
            pclText('Setup.Ui.Homepage.Tutorial')
          }}</PButton>
        </div>
      </div>
    </PCard>
    <PCard :title="pclText('Setup.Ui.FeatureHide.Title')" body-layout="stack">
      <span class="pcl-text feature-hide-desc">{{
        pclText('Setup.Ui.FeatureHide.Description')
      }}</span>
      <div class="feature-hide-grid">
        <template v-for="group in featureHideGroups" :key="group.label">
          <span class="pcl-text feature-hide-label">{{ pclText(group.label) }}</span>
          <div class="feature-hide-checks">
            <PCheckBox
              v-for="item in group.items"
              :key="item.key"
              disabled
              :id="`PageSetupUI-${item.key}`"
              :title="'tooltip' in item ? pclText(item.tooltip) : undefined"
              :label="pclText(item.label)"
              v-model="values[item.key]"
            />
          </div>
        </template>
      </div>
    </PCard>
  </div>
</template>

<style scoped>
.logo-image-actions {
  justify-content: start;
}
.feature-hide-desc {
  margin-bottom: 8px;
}
.feature-hide-grid {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  column-gap: 18px;
  row-gap: 8px;
  align-items: start;
}
.feature-hide-label {
  line-height: 26px;
}
.feature-hide-checks {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(110px, 1fr));
  gap: 6px 12px;
  align-items: center;
}
.homepage-settings {
  display: flex;
  container-type: inline-size;
  flex-direction: column;
  gap: 15px;
  padding: 0 25px 20px;
}
.setup-radio-options {
  display: flex;
  margin-left: -1px;
}
.setup-radio-options > .pcl-radio {
  flex: 1 1 0;
  min-width: 0;
  min-height: 22px;
}
.homepage-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 20px;
}
.homepage-actions :deep(.mybutton) {
  min-height: 35px;
  min-width: 140px;
  padding: 0 13px;
}
.homepage-hint {
  white-space: pre-line;
}
.homepage-hint-link {
  border: 0;
  background: none;
  color: inherit;
  padding: 0 0 0 6px;
  cursor: pointer;
  text-decoration: underline;
  font: inherit;
}
</style>
