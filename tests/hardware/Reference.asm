; Optional x64 test helper. Only the test project loads this module.
; RCX = case number, RDX = A, R8 = B, R9 = snapshot (seven 64-bit slots).
; Each fixed instruction runs after seeding only the six arithmetic flags.
; The flags and SETcc outputs are recorded before any flag-changing code.
.code
sample MACRO number:req, action:VARARG
    LOCAL other
    cmp ecx, number
    jne other
    mov ecx, DWORD PTR [r9+8]
    push r10
    popfq
    action
    jmp capture
other:
ENDM

Observe PROC
    mov rax, rdx
    xor edx, edx
    mov r10d, DWORD PTR [r9]
    and r10d, 08D5h

    ; 32-bit integer operands
    sample 0, add eax, r8d
    sample 1, adc eax, r8d
    sample 2, sub eax, r8d
    sample 3, sbb eax, r8d
    sample 4, inc eax
    sample 5, dec eax
    sample 6, neg eax
    sample 7, cmp eax, r8d
    sample 8, mul r8d
    sample 9, imul r8d
    sample 10, div r8d
    cdq
    sample 11, idiv r8d
    xor edx, edx
    sample 12, and eax, r8d
    sample 13, or eax, r8d
    sample 14, xor eax, r8d
    sample 15, test eax, r8d
    sample 16, not eax
    sample 17, shl eax, cl
    sample 18, shr eax, cl
    sample 19, sar eax, cl
    sample 20, rol eax, cl
    sample 21, ror eax, cl
    sample 22, rcl eax, cl
    sample 23, rcr eax, cl
    sample 24, shld eax, r8d, cl
    sample 25, shrd eax, r8d, cl
    sample 26, bt eax, r8d
    sample 27, bts eax, r8d
    sample 28, btr eax, r8d
    sample 29, btc eax, r8d
    sample 30, bsf eax, eax
    sample 31, bsr eax, eax
    sample 32, bswap eax
    sample 33, popcnt eax, eax
    sample 34, lzcnt eax, eax
    sample 35, tzcnt eax, eax
    sample 36, blsi eax, eax
    sample 37, blsr eax, eax
    sample 38, cbw
    sample 39, cwde
    sample 40, cwd
    sample 41, cdq

    ; 64-bit integer operands
    sample 100, add rax, r8
    sample 101, adc rax, r8
    sample 102, sub rax, r8
    sample 103, sbb rax, r8
    sample 104, inc rax
    sample 105, dec rax
    sample 106, neg rax
    sample 107, cmp rax, r8
    sample 108, mul r8
    sample 109, imul r8
    sample 110, div r8
    cqo
    sample 111, idiv r8
    xor edx, edx
    sample 112, and rax, r8
    sample 113, or rax, r8
    sample 114, xor rax, r8
    sample 115, test rax, r8
    sample 116, not rax
    sample 117, shl rax, cl
    sample 118, shr rax, cl
    sample 119, sar rax, cl
    sample 120, rol rax, cl
    sample 121, ror rax, cl
    sample 122, rcl rax, cl
    sample 123, rcr rax, cl
    sample 124, shld rax, r8, cl
    sample 125, shrd rax, r8, cl
    sample 126, bt rax, r8
    sample 127, bts rax, r8
    sample 128, btr rax, r8
    sample 129, btc rax, r8
    sample 130, bsf rax, rax
    sample 131, bsr rax, rax
    sample 132, bswap rax
    sample 133, popcnt rax, rax
    sample 134, lzcnt rax, rax
    sample 135, tzcnt rax, rax
    sample 136, blsi rax, rax
    sample 137, blsr rax, rax
    sample 138, cbw
    sample 139, cwde
    sample 140, cwd
    sample 141, cdq
    sample 142, cdqe
    sample 143, cqo
    ret     ; no matching case
capture:
    pushfq
    pop r10
    mov [r9+16],rax
    mov [r9+24],rdx
    mov [r9+32],r10
    setz BYTE PTR [r9+40]
    setnz BYTE PTR [r9+41]
    setb BYTE PTR [r9+42]
    setae BYTE PTR [r9+43]
    setbe BYTE PTR [r9+44]
    seta BYTE PTR [r9+45]
    setl BYTE PTR [r9+46]
    setge BYTE PTR [r9+47]
    setle BYTE PTR [r9+48]
    setg BYTE PTR [r9+49]
    seto BYTE PTR [r9+50]
    setno BYTE PTR [r9+51]
    sets BYTE PTR [r9+52]
    setns BYTE PTR [r9+53]
    setp BYTE PTR [r9+54]
    setnp BYTE PTR [r9+55]
    ret
Observe ENDP
END
