-- DEVONthink smart rule script: tell Managr the inbox changed.
-- Runs the sync in the background, since it asks DEVONthink for the inbox
-- and DEVONthink is busy running this rule until the script returns.
on performSmartRule(theRecords)
	set managr to (POSIX path of (path to home folder)) & "src/managr"
	set pathLine to "PATH=$HOME/.local/bin:$HOME/.local/share/mise/shims:/opt/homebrew/bin:/usr/bin:/bin"
	do shell script pathLine & " nohup node " & quoted form of (managr & "/adapters/devonthink.js") & " >/dev/null 2>&1 &"
end performSmartRule
