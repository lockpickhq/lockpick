# SPDX-License-Identifier: AGPL-3.0-only
# Answers the Windows open/save dialog of install-check.mjs through UI
# Automation: types the path in the dialog's name box and presses its button.
param([string]$Path, [string]$Shot)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
$A = [System.Windows.Automation.AutomationElement]
function Find($root, $prop, $value, $scope = 'Descendants') {
  $root.FindFirst([System.Windows.Automation.TreeScope]$scope, (New-Object System.Windows.Automation.PropertyCondition($prop, $value)))
}
$dialog = $null
foreach ($i in 1..40) {
  $dialog = Find $A::RootElement $A::ClassNameProperty '#32770'
  if ($dialog) { break }
  Start-Sleep -Milliseconds 500
}
try {
  if (-not $dialog) { throw 'no system dialog appeared' }
  Start-Sleep -Seconds 1
  $edit = $null
  # 1152: the folder picker's box; 1001 and 1148: the save and open boxes.
  foreach ($id in '1152', '1001', '1148') {
    $box = Find $dialog $A::AutomationIdProperty $id
    if ($box) {
      $edit = if ($box.Current.ClassName -eq 'Edit') { $box } else { Find $box $A::ClassNameProperty 'Edit' }
      if ($edit) { break }
    }
  }
  if (-not $edit) { throw 'no name box in the dialog' }
  # The box takes neither UI Automation's value nor, always, its focus: bring
  # the dialog forward (it opens with the cursor in the box) and type.
  Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h);'
  [void][W.U]::SetForegroundWindow([System.IntPtr]$dialog.Current.NativeWindowHandle)
  try { $edit.SetFocus() } catch { Write-Host 'the box did not take focus; typing where the cursor is' }
  Start-Sleep -Milliseconds 500
  [System.Windows.Forms.SendKeys]::SendWait('^a')
  [System.Windows.Forms.SendKeys]::SendWait(($Path -replace '([+^%~(){}\[\]])', '{$1}'))
  Start-Sleep -Milliseconds 800
  # The buttons do not take UI Automation's invoke either: Enter, then wait for
  # the dialog to go.
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
  foreach ($i in 1..20) {
    Start-Sleep -Milliseconds 500
    if (-not (Find $A::RootElement $A::ClassNameProperty '#32770')) { return }
  }
  throw 'the dialog stayed open after Enter'
}
catch {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save($Shot)
  throw
}
