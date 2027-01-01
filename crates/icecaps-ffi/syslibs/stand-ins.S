/* SPDX-License-Identifier: LGPL-2.1-or-later */
/* One stand-in for each line of functions.h, in its order (syslibs.c says what they are for). It jumps to the
 * address in icecaps_syslibs_target. IceCaps' constructor fills that; a call before it asks icecaps_syslibs_find. */
#ifndef __x86_64__
#error "the stand-ins are written for x86-64, the only architecture IceCaps is released for"
#endif
        .text

/* %r11d: the function's number. Keeps every register an argument can be in, al for variadic calls included. */
        .type   first_call, @function
first_call:
        .cfi_startproc
        .irp    reg, rdi, rsi, rdx, rcx, r8, r9, rax, r10
        push    %\reg
        .cfi_adjust_cfa_offset 8
        .endr
        sub     $136, %rsp      /* eight vector registers, and the stack aligned to 16 */
        .cfi_adjust_cfa_offset 136
        .irp    n, 0, 1, 2, 3, 4, 5, 6, 7
        movaps  %xmm\n, 16*\n(%rsp)
        .endr
        mov     %r11d, %edi
        call    icecaps_syslibs_find
        mov     %rax, %r11
        .irp    n, 0, 1, 2, 3, 4, 5, 6, 7
        movaps  16*\n(%rsp), %xmm\n
        .endr
        add     $136, %rsp
        .cfi_adjust_cfa_offset -136
        .irp    reg, r10, rax, r9, r8, rcx, rdx, rsi, rdi
        pop     %\reg
        .cfi_adjust_cfa_offset -8
        .endr
        jmp     *%r11
        .cfi_endproc
        .size   first_call, . - first_call

        .set    number, 0
        .macro  stand_in name
        .balign 16
        .globl  \name
        .hidden \name
        .type   \name, @function
\name:
        .cfi_startproc
        mov     icecaps_syslibs_target + 8 * number(%rip), %r11
        test    %r11, %r11
        jz      1f
        jmp     *%r11
1:      mov     $number, %r11d
        jmp     first_call
        .cfi_endproc
        .size   \name, . - \name
        .set    number, number + 1
        .endm

#define PW(name, answer) stand_in name
#define ALSA(name, answer, version) stand_in name
#define PULSE(name, answer, version) stand_in name
#define XCB(name, answer) stand_in name
#include "functions.h"

        .hidden icecaps_syslibs_target
        .hidden icecaps_syslibs_find
        .section .note.GNU-stack, "", @progbits
