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
  # The box does not take UI Automation's value: focus it and type.
  $edit.SetFocus()
  Start-Sleep -Milliseconds 500
  [System.Windows.Forms.SendKeys]::SendWait('^a')
  [System.Windows.Forms.SendKeys]::SendWait(($Path -replace '([+^%~(){}\[\]])', '{$1}'))
  Start-Sleep -Milliseconds 800
  $ok = Find $dialog $A::AutomationIdProperty '1' 'Children'
  if (-not $ok) { throw 'no confirm button in the dialog' }
  $ok.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}
catch {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save($Shot)
  throw
}
