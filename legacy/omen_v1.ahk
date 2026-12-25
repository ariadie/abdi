#Requires AutoHotkey v2.0

^+u::     
{                        
    A_Clipboard := StrUpper(A_Clipboard)
    Send "^v"
}

^+l::                                              
{
    A_Clipboard := StrLower(A_Clipboard)
    Send "^v"
}


^+k::
{
    txt := StrTitle(A_Clipboard)
	
    txt := StrReplace(txt, "And ", "and ")
    txt := StrReplace(txt, "A ", "a ")
    txt := StrReplace(txt, "Of ", "of ")

    ; Huruf pertama setelah "_" tetap kapital
    pos := 1
    while pos := RegExMatch(txt, "_([a-z])", &m, pos)
    {
        txt := SubStr(txt, 1, pos) . StrUpper(m[1]) . SubStr(txt, pos + 2)
        pos += 2
    }

    ; Huruf pertama setelah "-" tetap kapital
    pos := 1
    while pos := RegExMatch(txt, "-([a-z])", &m, pos)
    {
        txt := SubStr(txt, 1, pos) . StrUpper(m[1]) . SubStr(txt, pos + 2)
        pos += 2
    }

    A_Clipboard := txt
    Send "^v"
}


^+8::
{                                                            
    A_Clipboard := StrReplace(A_Clipboard," ","_")
    Send "^v"
}

^+9::
{                                                            
    A_Clipboard := StrReplace(A_Clipboard,"_"," ")
    Send "^v"
}

^+s::
{                                                            
    A_Clipboard := StrReplace(A_Clipboard," ","_")
    Send "^v"
}


^+p::
{                                                            
    A_Clipboard := StrReplace(A_Clipboard," ","_")
    Send "^v"
}

^+0::
{
	MsgBox(A_AhkVersion)
}

^+d::
{
	Send(FormatTime(A_Now, "yyyy-MM-dd"))
}

^+e::
{
	Send(FormatTime(A_Now, "yyyyMMdd"))
}

^+a::
{
	Send(FormatTime(A_Now, "yyyy-MM-dd HH:mm"))
}

;^+c::
;{
;	Send("Code " . FormatTime(A_Now, "yyyy-MM-dd"))
;}

^+7::
{
    A_Clipboard := StrReplace(A_Clipboard, "D:\GDrive\@ProjectA\moo-mrpp\", "")
    Send "^v"
}